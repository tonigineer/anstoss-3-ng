//! Being a national coach (NATIONALMANNSCHAFT.md in the RE repo): whether
//! the national team plays this week, giving the job up, looking for
//! foreign players to talk into changing their nation, and arranging his
//! team's friendlies in the international windows.

use crate::calendar::Calendar;
use crate::load;
use crate::records::Records;
use crate::season_odds::{NATIONAL_COUNT, NATIONAL_SQUAD, NATIONAL_TEAMS, NATIONS, NATION_STRENGTH};

/// A national team's record (`0xa9d660[nation]`, its data 0x20 in): the
/// coach's number, twice (club +0x8a and +0x8b when it is loaded), and the
/// day of its next match (the club's +0xb44, a team's +0x250).
const COACH: usize = 0xa8 - 0x20;
const NEXT_DAY: usize = 0x250 - 0x20;
/// Set, any match still to come counts as this week's (`DAT_00b5dfc4`,
/// set as the tournament's squads are named, [`tournament_squads`];
/// TRAINING-KURZ.md).
const ANY_DAY_AHEAD: usize = 0xb5dfc4;
/// A human's national key, eight bytes each by his number: the nation and
/// the team's number, 200 (`FUN_006b9755`).
const KEY_NATION: usize = 0xb5d172;
const KEY_TEAM: usize = 0xb5d174;
const KEY: usize = 8;

/// Why a coach left (`FUN_006fdf90`'s second argument): he resigned.
pub const RESIGNED: u8 = 4;
/// Fit players a coach must have for his team's match this week before the
/// turn may end (`FUN_00650b84` asm 0x652467 and `FUN_0065270d` asm
/// 0x652a0d, `0x11 < count`); a player counts as hurt once he has been
/// out for a week, his +0x2c at 7 days or more.
const FIT_ENOUGH: usize = 18;
const FIT_DAYS: i32 = 7;
/// The year calendar's international row: `FUN_00629d80` reads it at
/// `DAT_008914e0 + day * 4` and keeps the flag in its top byte; of those,
/// 0x04000000 ("Nat.-Freund.") and 0x08000000 ("WM-Quali") mark an
/// international window (`FUN_0067dc44`).
const INTERNATIONAL_ROW: usize = 0;
const WINDOW_FLAGS: [u32; 2] = [0x0400_0000, 0x0800_0000];

/// A national team's saved block, if `nation` is a nation.
fn team_block(records: &Records, nation: i16) -> Option<&[u8]> {
    if !usize::try_from(nation).is_ok_and(|n| n < NATIONS) {
        return None;
    }
    records.block(&format!("{NATIONAL_TEAMS:#x}[{nation}]"))
}

/// Whether the national team of `nation` plays this week (`FUN_0067db00`):
/// its next match after the week's first day and before the next week's,
/// or, with `DAT_00b5dfc4` set, any match still to come.
pub fn plays_this_week(records: &Records, nation: i16) -> bool {
    let Some(team) = team_block(records, nation) else {
        return false;
    };
    let next = i16::from_le_bytes([team[NEXT_DAY], team[NEXT_DAY + 1]]);
    let today = records.globals.get::<i16>(0xb5cbd4);
    let week = records.globals.week_start();
    (records.globals.get::<i32>(ANY_DAY_AHEAD) != 0 && next >= today)
        || (week < next && i32::from(next) < i32::from(week) + 7)
}

/// The most a coach may name (`FUN_0051b6fe`'s cap, the count
/// `FUN_0051ca6c` calls full): 0x16.
pub const SQUAD_MOST: usize = 0x16;

/// The squad the team block keeps: its count at +0x112 and the ids at
/// +0x1f2, the loaded club's list at its +0xe2 and +0xb50.
pub fn squad_ids(records: &Records, nation: i16) -> Vec<u16> {
    let Some(team) = team_block(records, nation) else {
        return Vec::new();
    };
    let count = i16::from_le_bytes([team[NATIONAL_COUNT], team[NATIONAL_COUNT + 1]]).max(0) as usize;
    (0..count)
        .filter_map(|k| team.get(NATIONAL_SQUAD + 2 * k..NATIONAL_SQUAD + 2 * k + 2))
        .map(|w| u16::from_le_bytes([w[0], w[1]]))
        .collect()
}

/// Call `id` up into a squad the picker holds beside its dialog
/// (`FUN_0051b6fe`): nothing for id 0, nothing once 22 are named or he
/// already stands in the list; else he lands after the last player whose
/// main position does not beat his — the loop compares the handle's +3,
/// the byte the cache copies from the record's +0x21d (`FUN_00636638`),
/// the first of his positions, and shifts every bigger one along — so
/// the list runs keepers first, strikers last.  Answers whether he went
/// in.
pub fn call_up(squad: &mut Vec<u16>, records: &Records, id: u16) -> bool {
    if id == 0 || squad.len() >= SQUAD_MOST || squad.contains(&id) {
        return false;
    }
    // A record the save does not keep reads position 0, under every
    // real one; the original reads the byte off the handle it loads.
    let position = records.player(id).map_or(0, |p| p.positions()[0]);
    let position_of = |&id: &u16| records.player(id).map_or(0, |p| p.positions()[0]);
    squad.push(0);
    let mut at = squad.len() - 1;
    while at > 0 && position_of(&squad[at - 1]) > position {
        squad.swap(at, at - 1);
        at -= 1;
    }
    squad[at] = id;
    true
}

/// Send `id` home from a squad the picker holds (`FUN_0051b819`): he
/// must stand in it, and then every copy of him goes, the rest shifting
/// down.  Answers whether any did.
pub fn send_home(squad: &mut Vec<u16>, id: u16) -> bool {
    let was = squad.len();
    squad.retain(|&player| player != id);
    squad.len() != was
}

/// Write the picked squad back into the team's block, as the menu's
/// `FUN_0063df96` copies the loaded club's list into the record: the
/// count at +0x112 and the ids at +0x1f2, the ids past the count left
/// standing as the original leaves them.
pub fn set_squad(records: &mut Records, nation: i16, squad: &[u16]) {
    if !usize::try_from(nation).is_ok_and(|n| n < NATIONS) {
        return;
    }
    let Some(team) = records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]")) else {
        return;
    };
    team[NATIONAL_COUNT..NATIONAL_COUNT + 2].copy_from_slice(&(squad.len() as i16).to_le_bytes());
    for (k, &id) in squad.iter().enumerate() {
        let at = NATIONAL_SQUAD + 2 * k;
        if at + 2 > team.len() {
            break;
        }
        team[at..at + 2].copy_from_slice(&id.to_le_bytes());
    }
}

/// How many of the national squad are fit (`FUN_00650b84` asm 0x652426
/// and `FUN_0065270d` asm 0x6529cb: the club's squad list at its +0xe2 —
/// record 0x112 and 0x1f2 — one counted while his days of injury at his
/// +0x2c stand below a week).
pub fn fit_squad(records: &Records, nation: i16) -> usize {
    squad_ids(records, nation)
        .into_iter()
        .filter(|&player| {
            records
                .player(player)
                .is_some_and(|p| load::days_to(&records.globals, p.injured_to()) < FIT_DAYS)
        })
        .count()
}

/// Whether the week's Wednesday is an international day (`FUN_0067dc44`'s
/// first gate over `FUN_00629d80`): row 0 of the calendar, its top byte
/// one of the window flags, on `DAT_00b5cbd6 + 3`.  `FUN_00629d80` also
/// blanks the flag 0x02000000 under some condition (`FUN_0067bbed`);
/// either way it is no window.
pub fn window_wednesday(calendar: &Calendar, week_start: i16) -> bool {
    let wednesday = (i32::from(week_start) + 3).max(0) as usize;
    WINDOW_FLAGS.contains(&(calendar.entry(INTERNATIONAL_ROW, wednesday) & 0x7f00_0000))
}

/// The week hub's gate when its turn ends (`CMyStartDialog::FUN_00650b84`
/// asm 0x6523d3; NATIONALMANNSCHAFT.md §4.3): a coach of a nation, a
/// window on the week's Wednesday, his team playing this week, and fewer
/// than 18 fit in his squad — the turn does not end; the hub shows its
/// alert (text 4966) and code −1600 opens his menu again (`FUN_0051db39`).
/// What the original does for a big enough squad instead, and between —
/// `FUN_006bca8c` and `FUN_0063a317` marking the squad's players for the
/// match — is club state the replica keeps nowhere, as in `internationals`.
pub fn squad_blocks_turn(records: &Records, calendar: &Calendar, nation: i16) -> bool {
    window_wednesday(calendar, records.globals.week_start())
        && plays_this_week(records, nation)
        && fit_squad(records, nation) < FIT_ENOUGH
}

/// The same gate on the hub of a coach without a club (`FUN_0065270d`
/// asm 0x65292f): it asks nothing of the calendar and alerts for nothing,
/// only code −1600 back to his menu.
pub fn squad_blocks_clubless_turn(records: &Records, nation: i16) -> bool {
    plays_this_week(records, nation) && fit_squad(records, nation) < FIT_ENOUGH
}

/// The week's turns, a word per human by his number (`DAT_00b5cba4`, five
/// words): the week start clears them (`FUN_0064e40f`, not right after a
/// load); a club's turn and a clubless coach's end on 1 (`FUN_00650b84`,
/// `FUN_0065270d`), the national week turn on 3 (`FUN_00653bab`). Only a
/// clear word posts a club turn (event 100) or a clubless one (0x65); one
/// without bit 2 the national week turn (0xc1).
const TURN_WORDS: usize = 0xb5cba4;
const TURN_WORD_COUNT: usize = 5;
pub const CLUB_TURN_DONE: u16 = 1;
pub const NATIONAL_TURN_DONE: u16 = 3;
const NATIONAL_TURN_BIT: u16 = 2;

/// The turn word of the human numbered `number` (his slot and one).
pub fn turn_word(records: &Records, number: usize) -> u16 {
    if number >= TURN_WORD_COUNT {
        return 0;
    }
    records.globals.get::<u16>(TURN_WORDS + 2 * number)
}

pub fn set_turn_word(records: &mut Records, number: usize, word: u16) {
    if number < TURN_WORD_COUNT {
        records.globals.put::<u16>(TURN_WORDS + 2 * number, word);
    }
}

/// The week start's `memset(&DAT_00b5cba4, 0, 10)`.
pub fn clear_turn_words(records: &mut Records) {
    for number in 0..TURN_WORD_COUNT {
        set_turn_word(records, number, 0);
    }
}

/// Whether the coach numbered `number` gets his national week turn
/// (`FUN_0064e40f`'s post of 0xc1): his word without bit 2 and his team
/// playing this week.
pub fn week_turn_due(records: &Records, number: usize, nation: i16) -> bool {
    turn_word(records, number) & NATIONAL_TURN_BIT == 0 && plays_this_week(records, nation)
}

/// The coach's own block (`0xa55978 + (coach − 1) × 0x9c0`, its data 0x20
/// in), which `FUN_0063a88f` copies into the loaded national club: the
/// training plan to the club's +0xc0a from +0x84, and `FUN_0063c772` the
/// line-up's special settings from +0x9ae.
const COACH_RECORDS: u32 = 0xa55978;
const COACH_PLAN: usize = 0x84 - 0x20;
const COACH_LINE_UP_FLAGS: usize = 0x9ae - 0x20;
/// The tactics' players of a national club by id (0 none) — to spare, to
/// collect a yellow card, the opponent's to foul and to provoke — where
/// their getters and setters keep them for an id with 0x8000 in its top
/// bits (`FUN_0069bec0`/`FUN_0069bf78` … `FUN_0069c313`/`FUN_0069c3cb`:
/// `DAT_00a559ec` + (club +0x8a − 1) × 0x9c0, the coach's +0x74); and the
/// special win bonus, club +0xb0 from and to his +0x7c (`FUN_0063a88f`,
/// `FUN_0063adba`).
const COACH_PICKS: usize = 0x74 - 0x20;
const COACH_BONUS: usize = 0x7c - 0x20;

fn coach_record_mut(records: &mut Records, nation: i16) -> Option<&mut [u8]> {
    let coach = usize::from(coach_number(records, nation));
    (1..=4).contains(&coach).then(|| records.block_mut(&format!("{COACH_RECORDS:#x}[{}]", coach - 1))).flatten()
}

/// One of the coach's four tactics players by id, as its setter writes
/// it at once.
pub fn set_pick(records: &mut Records, nation: i16, which: usize, id: u16) {
    let Some(block) = coach_record_mut(records, nation) else { return };
    if let Some(word) = block.get_mut(COACH_PICKS + 2 * which..COACH_PICKS + 2 * which + 2) {
        word.copy_from_slice(&id.to_le_bytes());
    }
}

/// A team's players by id in the order its loaded club lists them: who
/// has a record of those its block names.
fn squad_order(records: &Records, team: &crate::records::Team) -> Vec<u16> {
    team.players().into_iter().filter(|&id| records.player(id).is_some()).collect()
}

/// The coach's tactics players as places in the squads: the own two in
/// the national team's, the opponent's two in the team its block names
/// next, a national team's under [`crate::season::NATIONAL_SLOT`].
fn picks(
    records: &Records,
    data: &crate::data::Data,
    nation: i16,
    own: &[u16],
    ids: [u16; crate::tactics::PICKS],
) -> [Option<crate::tactics::Pick>; crate::tactics::PICKS] {
    use crate::season::NATIONAL_SLOT;
    use crate::tactics::{FOUL, Pick};
    let own_club = (NATIONAL_SLOT, usize::from(nation as u16));
    let (theirs, their_club) = match next_opponent(records, nation) {
        Some((land, TEAM, _)) => (
            team(records, i16::from(land)).map(|t| squad_order(records, &t)).unwrap_or_default(),
            Some((NATIONAL_SLOT, usize::from(land))),
        ),
        Some((land, number @ 0.., _)) => (
            records.team(land.into(), number as u16).map(|t| squad_order(records, t)).unwrap_or_default(),
            data.world.slot_of(land.into()).map(|slot| (slot, number as usize)),
        ),
        _ => (Vec::new(), None),
    };
    std::array::from_fn(|i| {
        let (squad, club) = if i < FOUL { (own, Some(own_club)) } else { (&theirs[..], their_club) };
        let place = squad.iter().position(|&id| id == ids[i] && id != 0)?;
        Some(Pick { club: club?, place })
    })
}

fn coach_record(records: &Records, nation: i16) -> Option<&[u8]> {
    let coach = usize::from(coach_number(records, nation));
    (1..=4).contains(&coach).then(|| records.block(&format!("{COACH_RECORDS:#x}[{}]", coach - 1))).flatten()
}

/// The national team's block as a team record: the national club's
/// fields stand where a club's do (`FUN_0063a88f`, `FUN_00636101`).
pub fn team(records: &Records, nation: i16) -> Option<crate::records::Team> {
    crate::records::Team::new(team_block(records, nation)?).ok()
}

/// The national club released into its block (`FUN_0063df96` →
/// `FUN_0063de51`): the team record's fields back where [`team`] read
/// them.
pub fn store_team(records: &mut Records, nation: i16, team: &crate::records::Team) {
    if !usize::try_from(nation).is_ok_and(|n| n < NATIONS) {
        return;
    }
    if let Some(block) = records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]")) {
        let n = block.len().min(team.bytes().len());
        block[..n].copy_from_slice(&team.bytes()[..n]);
    }
}

/// The national club as the week turn loads it (`FUN_0063dd1c` with 200,
/// `FUN_0063a88f`): its squad, eleven, bench and system from the team's
/// block, a co-trainer always (club +0x84 := 1), the coach's training
/// plan and line-up settings from his block. The eleven and the bench
/// lose whoever is not in the squad (`FUN_00696a08`), and with "Co-Trainer
/// stellt auf" ticked the co-trainer lines the team up — in a system of
/// his choosing, or with bit 4 in the one it stands in (`FUN_00653bab` →
/// `FUN_0042c802` with 6 or 2, the bench by `FUN_0042a828`).
pub fn club_state(records: &Records, data: &crate::data::Data, nation: i16) -> Option<crate::season::ClubState> {
    use crate::autolineup::{AUTO_FREE, AUTO_OLD, FOREIGNERS, FREE};
    let mut club = loaded_club(records, data, nation)?;
    if club.line_up_flags & (AUTO_FREE | AUTO_OLD) != 0 {
        let mode = if club.line_up_flags & AUTO_OLD != 0 { FOREIGNERS } else { FREE | FOREIGNERS };
        crate::autolineup::co_trainer(&data.rules.pitch, &mut club, mode);
        crate::autolineup::bench(&data.rules.pitch, &mut club);
    }
    Some(club)
}

/// The national club as the turn before its match loads it
/// (`CMyStartDialog::FUN_0065427a`, event 0xc0): as the loader leaves it,
/// no co-trainer lining it up; each man's ban for the match's kind set
/// anew (`FUN_0062f609(club, −1)`), whoever may not play for his nation
/// off the eleven and the bench (`FUN_00696631`), and the tactics'
/// marking laid against the opponent's eleven as its block keeps it
/// (`FUN_006971c7`). The original lines a computer opponent up first
/// (`FUN_0042a76e`), which the replica has no national line-up for.
pub fn match_club_state(records: &Records, data: &crate::data::Data, nation: i16) -> Option<crate::season::ClubState> {
    let mut club = loaded_club(records, data, nation)?;
    let own = team(records, nation)?;
    if NATIONAL_KINDS.contains(&own.next_kind()) {
        for status in &mut club.status {
            status.suspended = national_ban(records, status.nations[0], status.id);
        }
    }
    for p in 0..club.players.len() {
        let free = club.status.get(p).is_some_and(|s| may_play(records, s, nation as u8));
        if !free {
            club.lineup.remove(p);
        }
    }
    let opponent = next_opponent(records, nation).and_then(|(land, number, _)| match number {
        TEAM => team(records, i16::from(land)).map(|t| (t.lineup(), t.spots())),
        _ => records.team(u16::from(land), number as u16).map(|t| (t.lineup(), t.spots())),
    });
    if let Some((their_ids, their_spots)) = opponent {
        let pitch = &data.rules.pitch;
        let eleven = |ids: [u16; 11], spots: [[i16; 2]; 11]| -> [(u16, u8, i16); 11] {
            std::array::from_fn(|k| (ids[k], pitch.kind_under((spots[k][0], spots[k][1])), spots[k][0]))
        };
        let ids = club.lineup.field.map(|k| k.and_then(|k| club.status.get(k)).map_or(0, |s| s.id));
        let ours = eleven(ids, club.lineup.spots.map(|(x, y)| [x, y]));
        club.marking.by_tactics(own.passing(), &ours, &eleven(their_ids, their_spots));
    }
    Some(club)
}

/// The kinds of a national team's matches (`FUN_0062f66d`'s 12 to 15),
/// whose bans the nation's own list keeps.
const NATIONAL_KINDS: std::ops::RangeInclusive<u8> = 12..=15;

/// The nations' ban lists (`0x1ba149e + nation × 0x64`, in the block of
/// `0x1ba07c0` whose data starts at 0x1ba07e0): 25 entries of four bytes,
/// a man's id and his ban (`FUN_006b871a`).
const BAN_LISTS: usize = 0x1ba149e - 0x1ba07e0;
const BAN_LIST: usize = 0x64;
const BAN_ENTRY: usize = 4;
const BAN_ENTRIES: usize = 25;

/// A man's ban for his nation's matches (`FUN_006b871a` on the list of
/// his first nation, the player's +0x24): his entry's byte, none when the
/// list does not name him.
pub fn national_ban(records: &Records, nation: u8, id: u16) -> u8 {
    let Some(block) = records.block(&format!("{DATE_ENTRIES:#x}")) else { return 0 };
    let list = BAN_LISTS + usize::from(nation) * BAN_LIST;
    (0..BAN_ENTRIES)
        .filter_map(|k| block.get(list + k * BAN_ENTRY..list + k * BAN_ENTRY + 3))
        .find(|e| u16::from_le_bytes([e[0], e[1]]) == id)
        .map_or(0, |e| e[2])
}

/// The kinds a ban list's entry keeps at +3 (`FUN_006b8521`): a second
/// yellow's, the yellows', a straight red's.
const BAN_SECOND_YELLOW: u8 = 0x40;
const BAN_YELLOWS: u8 = 0x20;
const BAN_RED: u8 = 0x80;
/// The live +0x57 bits (R+0x25b) the qualifier's end reads: played, a
/// yellow, a second yellow, a straight red.
const PLAYED: u8 = 1;
const CAUTIONED: u8 = 8;
const SECOND_YELLOW: u8 = 0x10;
const STRAIGHT_RED: u8 = 0x20;
/// A qualifier's straight red bans at most this many matches.
const RED_MOST: u8 = 10;

/// A nation after its qualifier (`FUN_006b8521` on its ban list, which
/// the matchday's end `FUN_007108d3` calls for both sides through
/// `FUN_0067dd06`, its second argument nought): every ban of the list
/// runs a match shorter, one of a match or less leaving the list
/// (`FUN_006b83a1`); then each man of the squad who played counts a cap
/// (L+0x61, R+0x266), and his card books a ban into the list's first
/// free entry (`FUN_006b83f7`): a second yellow one match, a straight red
/// the matches its kind gave at the sending-off (`FUN_00674a06` for a
/// qualifier: a third of [`crate::matches::RED_BANS`] and one, ten at
/// most; for a tournament's match, `kind` 0x02000000, a quarter and
/// one), a yellow lifts his national yellows (R+0x23a) and at each
/// second bans him one match; his red's matches (R+0x23b) go back to
/// nought. The next qualifier's line-up reads the list ([`national_ban`])
/// and leaves the banned man out. `red_kinds` are the side's straight
/// reds and their kinds ([`crate::sim::Side::red_kinds`]). The group's
/// table takes the score before ([`book_group_result`]). Seams: the
/// nation's list of its most capped men (`FUN_005dc461`), and the
/// tournament's scorers (`FUN_006b8521`'s second argument one from
/// `FUN_0067e911`: `FUN_006b883f` with the man's goals, +0xc3).
pub fn book_qualifier(records: &mut Records, nation: u8, kind: u32, red_kinds: &[(u16, i16)]) {
    let red_share = if kind & 0x7f00_0000 == TOURNAMENT_FLAG { 4 } else { 3 };
    let squad = team(records, i16::from(nation)).map(|t| t.players()).unwrap_or_default();
    let list = BAN_LISTS + usize::from(nation) * BAN_LIST;
    let Some(block) = records.block_mut(&format!("{DATE_ENTRIES:#x}")) else { return };
    let Some(entries) = block.get_mut(list..list + BAN_ENTRIES * BAN_ENTRY) else { return };
    for e in entries.chunks_exact_mut(BAN_ENTRY) {
        if u16::from_le_bytes([e[0], e[1]]) == 0 {
            continue;
        }
        if e[2] < 2 {
            e.fill(0);
        } else {
            e[2] -= 1;
        }
    }
    let mut bans: Vec<(u16, u8, u8)> = Vec::new();
    for id in squad {
        let Some(p) = records.player_mut(id) else { continue };
        let bits = p.match_bits();
        if bits & PLAYED == 0 {
            continue;
        }
        p.set_kind_12_matches(p.kind_12_matches().wrapping_add(1));
        if bits & SECOND_YELLOW != 0 {
            bans.push((id, 1, BAN_SECOND_YELLOW));
        } else if bits & STRAIGHT_RED != 0 {
            let games = red_kinds.iter().find(|r| r.0 == id).map_or(p.national_red_ban(), |r| {
                (crate::matches::RED_BANS[(r.1 & 0x1f) as usize] / red_share + 1).min(RED_MOST)
            });
            bans.push((id, games, BAN_RED));
        } else if bits & CAUTIONED != 0 {
            let yellows = p.national_yellows().wrapping_add(1);
            p.set_national_yellows(yellows);
            if yellows & 1 == 0 {
                bans.push((id, 1, BAN_YELLOWS));
            }
        }
        p.set_national_red_ban(0);
    }
    let Some(entries) = records.block_mut(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get_mut(list..list + BAN_ENTRIES * BAN_ENTRY)) else {
        return;
    };
    for (id, games, kind) in bans {
        if let Some(e) = entries.chunks_exact_mut(BAN_ENTRY).find(|e| u16::from_le_bytes([e[0], e[1]]) == 0) {
            e.copy_from_slice(&[id as u8, (id >> 8) as u8, games, kind]);
        }
    }
}

/// A qualifier's score booked in its group (`FUN_006b81fd`, which the
/// matchday's end `FUN_0067dd06` calls first): the group is the match
/// kind's low byte by thirty (`0x1ba07e0 + group × 0xda`) — a
/// tournament's group match (`FUN_0067e911`, kind 0x02000000) is in the
/// group its low six bits by eight name, after the qualifiers' six
/// (`0x1ba0cfc + group × 0xda`) — the home and
/// away nations' places in its list (`FUN_006b7d62`, the first place when
/// a nation is not there), and the cell at +0xe + home × 0x18 + away × 4
/// takes the home goals (match +0xe), the away goals (+0x10) and two
/// noughts (`FUN_004a9330`).
pub fn book_group_result(records: &mut Records, kind: u32, home: u8, away: u8, goals: [i16; 2]) {
    let group = if kind & 0x7f00_0000 == TOURNAMENT_FLAG {
        QUALIFYING_GROUPS + ((kind & 0x3f) >> 3) as usize
    } else {
        ((kind & 0xff) / 30) as usize
    };
    let Some(e) = records.block_mut(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get_mut(group * DATE_ENTRY..(group + 1) * DATE_ENTRY)) else {
        return;
    };
    let count = usize::try_from(word(e, 0)).unwrap_or(0).min(DATE_NATIONS_MOST);
    let place = |n: u8| (0..count).find(|&k| word(e, DATE_NATIONS + 2 * k) == i16::from(n)).unwrap_or(0);
    let at = GROUP_RESULTS + place(home) * GROUP_RESULT_ROW + place(away) * 4;
    if let Some(cell) = e.get_mut(at..at + 4) {
        cell.copy_from_slice(&[goals[0] as u8, goals[1] as u8, 0, 0]);
    }
}

/// A tournament's knockout match booked (`FUN_0067e911` on a kind with
/// 0x80000, before both nations' [`book_qualifier`]): its tie (`0x1ba13cc`
/// + the kind's low six bits × 0xe) takes the score as a single game
/// that decides (`FUN_0067e6c9` → `FUN_004228a9`,
/// [`crate::europe_day::settle`]), and a human coaching the winner — the
/// home side where it scored more, else the visitor — earns the round's
/// marks (`FUN_006dd987`): fifty in the last sixteen, a hundred in the
/// quarter-finals, two hundred in the semi-finals, in the final three
/// hundred or a world cup's five hundred. The record of the round each
/// loser reached (`FUN_006414a9`, the table at `0xa7c260`, which no save
/// keeps), the human coaches' flags (`FUN_0067e660`) and the final's
/// titles (`FUN_006b50a4`) are not built; the final then closes the
/// tournament ([`close_final`]).
pub fn book_knockout(records: &mut Records, m: &crate::sim::Match) {
    let tie = (m.kind & 0x3f) as usize;
    let at = KNOCKOUT_TIES + tie * KNOCKOUT_TIE;
    if let Some(bytes) = records.block_mut(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get_mut(at..at + KNOCKOUT_TIE)) {
        let mut pairing = [0u8; crate::opponent::PAIRING];
        pairing.copy_from_slice(bytes);
        crate::europe_day::settle(&mut pairing, m);
        bytes.copy_from_slice(&pairing);
    }
    let world_cup = matches!(records.globals.start_year() % 4, 0 | 1);
    let marks = match tie {
        0..8 => 50,
        8..12 => 100,
        12..14 => 200,
        _ if world_cup => 500,
        _ => 300,
    };
    let winner = if m.goals[1] < m.goals[0] { m.ids[0] } else { m.ids[2] };
    human_marks(records, winner as u8 as i16, marks);
}

/// A record's byte beside the away kind (L+0x66, R+0x26b) that marks a
/// man away from his national team (L+0x67).
const NATIONAL_AWAY_KIND: usize = 0x26c;
const MARKED_AWAY: u8 = 0x10;

/// Whether a man may play for the national team of `nation`
/// (`FUN_0069692b` with club +0x103 at 200): of that nation (his +0x24
/// the club's +0x104), not banned, not hurt for a week, not away from
/// the national team (L+0x6c, the record's +0x1e8) nor marked so (L+0x67),
/// no long absence; a club's contract does not count.
pub fn may_play(records: &Records, status: &crate::season::Status, nation: u8) -> bool {
    let Some(record) = records.player(status.id) else { return false };
    let away = load::days_to(&records.globals, record.national_to());
    status.nations[0] == nation
        && status.suspended == 0
        && (status.injured < FIT_DAYS || status.injected)
        && away == 0
        && record.get::<u8>(NATIONAL_AWAY_KIND) & MARKED_AWAY == 0
        && status.long == 0
}

/// The national club as both turns load it, before the week turn's
/// co-trainer.
fn loaded_club(records: &Records, data: &crate::data::Data, nation: i16) -> Option<crate::season::ClubState> {
    let mut team = team(records, nation)?;
    // No human club's extra data behind a national team.
    team.set_human(0);
    let mut club = load::club_state_of(records, &team, data);
    club.co_trainer = true;
    club.national_seasons = Some(i32::from(records.globals.seasons()));
    // The eleven stand where the block keeps them, all on the pitch's
    // corner while no one has set them (club +0xae6).
    club.lineup.spots = team.spots().map(|[x, y]| (x, y));
    // The national shirt numbers (the record's +0x224, L+0x27).
    for (player, status) in club.players.iter_mut().zip(&club.status) {
        if let Some(record) = records.player(status.id) {
            player.shirt = record.get::<u8>(NATIONAL_SHIRT);
        }
    }
    if let Some(coach) = coach_record(records, nation) {
        if let Some(plan) = coach.get(COACH_PLAN..COACH_PLAN + crate::training::PLAN) {
            club.training = crate::training::Training::new(plan.try_into().ok()?, team.training_flags());
        }
        if let Some(flags) = coach.get(COACH_LINE_UP_FLAGS..COACH_LINE_UP_FLAGS + 2) {
            club.line_up_flags = u16::from_le_bytes([flags[0], flags[1]]);
        }
        if let Some(bonus) = coach.get(COACH_BONUS..COACH_BONUS + 4) {
            club.tactics.bonus = i32::from_le_bytes(bonus.try_into().ok()?);
        }
        if let Some(words) = coach.get(COACH_PICKS..COACH_PICKS + 2 * crate::tactics::PICKS) {
            let ids = std::array::from_fn(|k| u16::from_le_bytes([words[2 * k], words[2 * k + 1]]));
            let own: Vec<u16> = club.status.iter().map(|s| s.id).collect();
            club.tactics.picks = picks(records, data, nation, &own, ids);
        }
    }
    Some(club)
}

/// Whether the coach of `nation` gets his turn before its match today
/// (`FUN_006ef296` 0x6efde8 posting event 0xc0 for a national side whose
/// club +0x8a names a human, under `FUN_006ef262`): a human coaches the
/// team, its next match is today and against someone. The replica's day
/// list holds no national matches, so the team's next day stands for it.
pub fn match_turn_due(records: &Records, nation: i16) -> bool {
    let Some(block) = team_block(records, nation) else { return false };
    let next = i16::from_le_bytes([block[NEXT_DAY], block[NEXT_DAY + 1]]);
    coach_number(records, nation) != 0
        && next == records.globals.get::<i16>(0xb5cbd4)
        && next_opponent(records, nation).is_some()
}

/// The number a national team goes by beside its nation.
pub const TEAM: i16 = 200;

/// A national team's will to win, the same whatever its block holds:
/// `FUN_0069ee6d` answers 0x96 for a club whose id has any of its top
/// three bits set, as a national club's has.
pub const WILL: i16 = 0x96;

/// A player record's national shirt number.
const NATIONAL_SHIRT: usize = 0x224;

/// The national team's next opponent as its block names it (team +0x252,
/// +0x254, +0x256; the hub's other club, loaded while +0xb46 is set): the
/// land, the number — 200 a national team — and whether the team plays at
/// home (the venue 0 or less).
pub fn next_opponent(records: &Records, nation: i16) -> Option<(u8, i16, bool)> {
    let team = team(records, nation)?;
    (team.next_country() != 0).then(|| (team.next_country(), team.next_number(), team.next_venue() <= 0))
}

/// A national side lined up in the walk's fourth loop before a
/// qualifier or a friendly (`FUN_006ef296`, 0x6eff3b..0x6f0010): the
/// club loaded from its block (`FUN_0063dd1c` with 200), each man's ban
/// for the match's kind set anew unless the nation is played
/// (`FUN_0062f5d9`: `FUN_00676c03`, `FUN_0062f609` with
/// `FUN_00630ad9`'s 12 or 13), then, with no human coaching it (club
/// +0x8a nought), the co-trainer's eleven in a system of his choosing
/// (`FUN_0042a702`: `FUN_0042c802` with 6), the bench "Auto." fills
/// (`FUN_0042a828`) and what they count for (`FUN_006a18c2`), written
/// back into the block (`FUN_0063df96`). The co-trainer asks whether a
/// man may play by the national club's rules (`FUN_0069692b` with club
/// +0x103 at 200, [`may_play`]): his club's absence, its mark and his
/// contract do not count, so the national ones stand in their place. A
/// squad short of sixteen would call men up first (`FUN_0062fdc9`),
/// which waits; the co-trainer draws nothing. The ban marks stay on the
/// men (R+0x229): a man serving a club suspension comes back from the
/// international free of it.
pub fn line_up_computer(records: &mut Records, data: &crate::data::Data, nation: i16) {
    line_up_for_match(records, data, nation, QUALIFIER_FLAG, false);
}

/// [`line_up_computer`] before a match of the row's `kind`, `marked` when
/// the walk's first loop marked it for a human (+0x474): the bans are set
/// anew from the nation's list only for a marked match, a qualifier or a
/// friendly (`FUN_006ef296` 0x6efb8e..0x6efcc3, the kinds 0x08000000 and
/// 0x04000000); before a tournament's match (0x02000000) each man keeps
/// the ban his record holds (R+0x229, the load's object +0x30), so a man
/// still serving one sits out the group's first day.
pub fn line_up_for_match(records: &mut Records, data: &crate::data::Data, nation: i16, kind: u32, marked: bool) {
    use crate::autolineup::{FOREIGNERS, FREE};
    if coach_number(records, nation) != 0 {
        return;
    }
    let Some(mut club) = loaded_club(records, data, nation) else { return };
    let refresh = marked || matches!(kind & 0x7f00_0000, QUALIFIER_FLAG | FRIENDLY_FLAG);
    if refresh && !crate::opponent::played_nations(records).contains(&(nation as u16)) {
        // Into each man's object +0x30, which the kick-off's reset reads
        // and the store-back writes into R+0x229 (`FUN_006364e7`): the
        // nation's ban stands in place of his club's.
        for status in &mut club.status {
            status.suspended = national_ban(records, status.nations[0], status.id);
            if let Some(p) = records.player_mut(status.id) {
                p.set_suspension(status.suspended);
            }
        }
    }
    for status in &mut club.status {
        let Some(record) = records.player(status.id) else { continue };
        let other_nation = status.nations[0] != nation as u8;
        status.away = load::days_to(&records.globals, record.national_to()).max(i32::from(other_nation));
        status.away_kind = record.get::<u8>(NATIONAL_AWAY_KIND);
        status.contract = None;
    }
    crate::autolineup::co_trainer(&data.rules.pitch, &mut club, FREE | FOREIGNERS);
    crate::autolineup::bench(&data.rules.pitch, &mut club);
    store_line_up(records, data, nation, &club);
}

/// The national club written back as the turn ends (`FUN_0063df96`): its
/// eleven and bench by id, where they stand, its system and what they
/// count for.
pub fn store_line_up(records: &mut Records, data: &crate::data::Data, nation: i16, club: &crate::season::ClubState) {
    let Some(mut team) = team(records, nation) else { return };
    let squad = team.players();
    let id = |k: Option<usize>| -> u16 { k.and_then(|k| squad.get(k).copied()).unwrap_or(0) };
    team.set_lineup(club.lineup.field.map(id));
    team.set_bench(club.lineup.bench.map(id));
    team.set_spots(club.lineup.spots.map(|(x, y)| [x, y]));
    team.set_formation(club.formation as u8);
    let parts = club
        .strengths
        .unwrap_or_else(|| data.rules.pitch.parts(&club.lineup, &club.players, &club.fitness));
    team.set_strengths(parts.map(|p| p as i16));
    club.marking.write(&mut team);
    // What the comparison and the short training change: the areas, who
    // goes forward at set pieces, the passing and the training's flags
    // into the team (`FUN_0063adba` copying the club back), the training
    // plan into the coach's block (club +0xc0a to his +0x84).
    // And the tactics: the offside trap's strength, the style, effort,
    // hardness and flags (club +0xa0, +0xa8 to +0xac to team +0xc6,
    // +0xcc to +0xd0) and the passing.
    team.set_areas(club.areas);
    team.set_set_piece(club.set_piece);
    club.tactics.write(&mut team);
    team.set_training_flags(club.training.flags);
    store_team(records, nation, &team);
    let coach = usize::from(coach_number(records, nation));
    if (1..=4).contains(&coach)
        && let Some(block) = records.block_mut(&format!("{COACH_RECORDS:#x}[{}]", coach - 1))
        && let Some(plan) = block.get_mut(COACH_PLAN..COACH_PLAN + crate::training::PLAN)
    {
        plan.copy_from_slice(&club.training.plan());
    }
    // The opponent's man to foul put to nought and the bonus written back
    // (`FUN_0063adba`: the coach's +0x78 := 0, +0x7c := club +0xb0).
    if let Some(block) = coach_record_mut(records, nation) {
        let foul = COACH_PICKS + 2 * crate::tactics::FOUL;
        block[foul..foul + 2].fill(0);
        block[COACH_BONUS..COACH_BONUS + 4].copy_from_slice(&club.tactics.bonus.to_le_bytes());
    }
}

/// The human in `slot` gives up his national team (`FUN_006b9872`): the
/// team's coach bytes and his key cleared, the nation off his record, the
/// last national station of his career closed for `reason`. The table of
/// who coaches whom at `0x1ba43b8` stays as it is, as in the original.
pub fn leave(records: &mut Records, slot: usize, reason: u8) {
    let id = slot + 1;
    let nation = records.globals.get::<u8>(KEY_NATION + id * KEY);
    if nation != 0
        && let Some(team) = records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]"))
    {
        team[COACH] = 0;
        team[COACH + 1] = 0;
    }
    records.globals.put::<u8>(KEY_NATION + id * KEY, 0);
    records.globals.put::<u16>(KEY_TEAM + id * KEY, 0);
    if let Some(manager) = records.managers.get_mut(slot) {
        manager.set_national_team(0);
    }
    crate::career::left_national_team(records, slot, reason);
}

/// A human manager's record: his season's points (+0x1f74, which
/// `FUN_006d6264` writes at the season's end through `FUN_006a5580` and
/// `FUN_006a55a8` reads) and how far his national team came (+0x1f76,
/// `FUN_006a55ec` from `FUN_0067e660`, read by `FUN_006a55ca`); and the
/// national contract `FUN_006a566c` sets: 1, the salary, the bonus per
/// round.
pub(crate) const SEASON_POINTS: usize = 0x1f74;
const NATIONAL_STAGE: usize = 0x1f76;
const CONTRACT_SET: usize = 0x1f78;
const CONTRACT_SALARY: usize = 0x1f7c;
const CONTRACT_BONUS: usize = 0x1f80;
/// The mode whose humans are listed only above standing 8
/// (`DAT_00b5cbc6`).
const LISTED_MODE: i16 = 9;
/// The most nations that offer a human their team (`FUN_006b9c81`'s
/// `local_e < 10`).
pub const OFFERS_MOST: usize = 10;

/// What one nation offers in dialog 356 (`CNationaltrainerWerden`, its
/// +0x1b98, +0x1bf4 and +0x1c30 by row).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Terms {
    pub nation: i16,
    pub salary: i32,
    pub bonus: i32,
}

/// The national coaches' turn of an even year (`FUN_006b9c81`, in the new
/// season's block before `FUN_0067c02f`): from the second season on, in
/// even start years only, every human leaves his national team
/// (`FUN_006b9872`, reason 0), and those standing above 8 — or every one
/// outside mode 9 — are listed, strongest first (an exchange sort on
/// the standing). Each listed one is offered, at most ten, his own nation
/// first when his national team came past the first stage (+0x1f76 > 1)
/// and he had one; then by his standing over the ranking's rows, his own
/// nation never again: 8 to 10, with 400 season points or the stage past
/// 1, rows 8..15 a third of the times and 15..25 half; 11 with 700
/// points or the stage from 3 rows 0..20 a third (else as 8); 12 to 15
/// with 1000 points or the stage from 4 rows 0..15 a third (else as 11);
/// below 8 with the stage past 2 rows 4..15 a fifth and 15..25 half. The
/// rows' draws stand where the original's are, some before the full
/// count is asked. The humans with offers, by their slot, in the list's
/// order (message 0xc2 each, `FUN_006c0102`, shown at once).
pub fn draw_offers(records: &mut Records, random: &mut crate::random::Random) -> Vec<(usize, Vec<i16>)> {
    if records.globals.get::<i16>(SEASON_AT) <= 1 || records.globals.start_year() % 2 != 0 {
        return Vec::new();
    }
    // (slot, standing, season points, stage, his nation)
    let mut listed: Vec<(usize, i32, i16, i16, i16)> = Vec::new();
    let mode = records.globals.mode();
    for slot in 0..usize::from(records.globals.humans()) {
        let Some(m) = records.managers.get(slot) else { continue };
        let standing = m.standing();
        if standing > 8 || mode != LISTED_MODE {
            listed.push((slot, standing, m.get(SEASON_POINTS), m.get(NATIONAL_STAGE), m.national_team()));
        }
        leave(records, slot, 0);
    }
    for i in 0..listed.len() {
        for j in i + 1..listed.len() {
            if listed[i].1 < listed[j].1 {
                listed.swap(i, j);
            }
        }
    }
    let rows: Vec<i16> = (0..25).map(|k| records.globals.get::<i16>(RANKING_AT + k * RANKING_ROW)).collect();
    let mut out = Vec::new();
    for &(slot, standing, points, stage, own) in &listed {
        let mut nations = Vec::new();
        if stage > 1 && own > 0 {
            nations.push(own);
        }
        // Rows `from..to`, each drawn `below(k)`; `full_first` asks the
        // count before the draw, as the later rows do.
        let mut offer = |from: usize, to: usize, k: u32, full_first: bool, nations: &mut Vec<i16>| {
            for &row in &rows[from..to] {
                if full_first && nations.len() >= OFFERS_MOST {
                    continue;
                }
                if row != 0 && row != own && random.below(k) == 0 && nations.len() < OFFERS_MOST {
                    nations.push(row);
                }
            }
        };
        let eight = points >= 400 || stage > 1;
        let eleven = points >= 700 || stage >= 3;
        let twelve = points >= 1000 || stage >= 4;
        let tier = match standing {
            8..=10 => 8,
            11 => if eleven { 11 } else { 8 },
            12..=15 => if twelve { 12 } else if eleven { 11 } else { 8 },
            _ => 0,
        };
        match tier {
            8 if eight => {
                offer(8, 15, 3, false, &mut nations);
                offer(15, 25, 2, true, &mut nations);
            }
            11 => offer(0, 20, 3, false, &mut nations),
            12 => offer(0, 15, 3, false, &mut nations),
            0 if (0..8).contains(&standing) && stage > 2 => {
                offer(4, 15, 5, false, &mut nations);
                offer(15, 25, 2, true, &mut nations);
            }
            _ => {}
        }
        if !nations.is_empty() {
            out.push((slot, nations));
        }
    }
    out
}

/// The first offer of each nation as dialog 356 opens
/// (`CNationaltrainerWerden::FUN_0051fcd9`, seven rounds apiece to
/// bargain): its flag at +0x1b2c stands set from the turn, so a nation
/// whose strength byte (`DAT_00ae6223`) is below 8 pays (5..10) × 50,000
/// and a bonus of (1..4) × 25,000, a stronger one (5..11) × 100,000 and
/// (4..7) × 25,000 (`DAT_00a3b38c`, `DAT_00a3b37c`, `DAT_00a3b3a4`).
pub fn first_terms(records: &Records, nations: &[i16], random: &mut crate::random::Random) -> Vec<Terms> {
    nations
        .iter()
        .filter(|&&n| n > 0)
        .map(|&nation| {
            let strength = records.countries.get::<u8>(crate::season_odds::NATION_STRENGTH + nation as usize);
            let (salary, bonus) = if strength < 8 {
                let salary = (random.below(5) as i32 + 6) * 50_000;
                (salary, (random.below(3) as i32 + 1) * 25_000)
            } else {
                let salary = (random.below(6) as i32 + 5) * 100_000;
                (salary, (random.below(3) as i32 + 4) * 25_000)
            };
            Terms { nation, salary, bonus }
        })
        .collect()
}

/// The human in `slot` takes the national team of `nation` on `terms`,
/// as the turn closes his dialog's OK (`FUN_006b9c81`'s last loop): he
/// leaves once more (`FUN_006b9872`, reason 0), becomes its coach
/// (`FUN_006b9755`: the team's coach bytes and his key, nation and 200,
/// the nation on his record, a national station of his career
/// `FUN_006fdb68`) and has the contract (`FUN_006a566c`). The national
/// club's own refresh behind it (`FUN_006a25c2` … `FUN_006b95ab`) is
/// club state the replica rebuilds from the records.
pub fn take(records: &mut Records, slot: usize, terms: Terms) {
    leave(records, slot, 0);
    let nation = terms.nation;
    if !(1..NATIONS as i16).contains(&nation) {
        return;
    }
    let id = slot + 1;
    if let Some(team) = records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]")) {
        team[COACH] = id as u8;
        team[COACH + 1] = id as u8;
    }
    records.globals.put::<u8>(KEY_NATION + id * KEY, nation as u8);
    records.globals.put::<u16>(KEY_TEAM + id * KEY, 200);
    if let Some(m) = records.managers.get_mut(slot) {
        m.set_national_team(nation);
    }
    crate::career::joined_national_team(records, slot, nation as u8);
    if let Some(m) = records.managers.get_mut(slot) {
        m.put::<i32>(CONTRACT_SET, 1);
        m.put::<i32>(CONTRACT_SALARY, terms.salary);
        m.put::<i32>(CONTRACT_BONUS, terms.bonus);
    }
}

/// The talks about changing nation, as the coach's human slot keeps them
/// in the save (`FUN_00634f89`'s source, the block standing at
/// `DAT_00a55728` = the slot's object at `0xa55708` plus 0x20, which the
/// save leaves out): an i16 count at the block's +0 and 20 entries of
/// six bytes from +2 — the player, the flags and the day
/// (`FUN_006b8b51` writes all three, today at `DAT_00b5cbd4`).  The flags
/// say how far it came: 1 the first word ("Vorgespräch", text 3475), 2
/// the offer ("Angebot", 3476) and 4 his answer ("Entscheidung", 3477).
const TALKS_AT: u32 = 0xa55708;
const TALKS_COUNT: usize = 0;
const TALKS_FIRST: usize = 2;
const TALK: usize = 6;
const TALKS_MOST: usize = 0x14;
/// His answer, whatever it was: set, the coach is sent away when he
/// picks the player again (the click's alert 3474).
pub const ANSWERED: u8 = 4;
/// How many talks a coach may have on his slate before his association
/// refuses any more (`FUN_0051f715`'s gate on the copied count, alert
/// 3479): ten, the eleventh entry already alerts.
pub const TALKS_ALLOWED: usize = 10;

fn word(b: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([b[at], b[at + 1]])
}

fn put16(b: &mut [u8], at: usize, v: i16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

/// What has been said to `player` in the talks of the human in `slot`
/// (`FUN_006b8f5f`): the flags of his entry over all twenty, 0 while he
/// stands in none — the id 0 the search never lists reads 0 as well.
pub fn talk_flags(records: &Records, slot: usize, player: u16) -> u8 {
    if player == 0 {
        return 0;
    }
    records.block(&format!("{TALKS_AT:#x}[{slot}]")).map_or(0, |b| {
        (0..TALKS_MOST)
            .find(|&k| word(b, TALKS_FIRST + k * TALK) as u16 == player)
            .map_or(0, |k| b[TALKS_FIRST + k * TALK + 2])
    })
}

/// How many talks the coach has on his slate (the count `FUN_00634f89`
/// copies to the front of its copy, and the search's click counts).
pub fn talk_count(records: &Records, slot: usize) -> usize {
    records
        .block(&format!("{TALKS_AT:#x}[{slot}]"))
        .map_or(0, |b| usize::try_from(word(b, TALKS_COUNT)).unwrap_or(0).min(TALKS_MOST))
}

/// The talks as the overview reads them (`CEinbuergerungsgespraeche`'s
/// fill, `FUN_0048dad5`, over all twenty of `FUN_00634f89`'s copy): the
/// entries that hold a player, in the save's order — the id 0 of the
/// free ones stands for no talk — with each one's flags.
pub fn talks(records: &Records, slot: usize) -> Vec<(u16, u8)> {
    records.block(&format!("{TALKS_AT:#x}[{slot}]")).map_or_else(Vec::new, |b| {
        (0..TALKS_MOST)
            .filter_map(|k| {
                let id = word(b, TALKS_FIRST + k * TALK) as u16;
                (id != 0).then(|| (id, b[TALKS_FIRST + k * TALK + 2]))
            })
            .collect()
    })
}

/// The players picked for those talks, shared by the human coaches
/// (`0x1c53d98`; `FUN_007635f7`): an i16 count and up to 50 entries of
/// six bytes — the player, the day of the talk and the coach's human id
/// (his record's +0x1a).
const SEARCH_AT: u32 = 0x1c53d98;
const SEARCH: usize = 6;
const SEARCH_MOST: usize = 0x32;

/// Whether this very coach has picked `player` for a talk already
/// (`FUN_00763518`, the click's first gate, alert 3478): an entry
/// naming him and the coach's id after the day.
pub fn searched(records: &Records, coach: u16, player: u16) -> bool {
    records.block(&format!("{SEARCH_AT:#x}")).is_some_and(|b| {
        let count = usize::try_from(word(b, 0)).unwrap_or(0).min(SEARCH_MOST);
        (0..count).any(|k| {
            word(b, 2 + k * SEARCH) as u16 == player && word(b, 2 + k * SEARCH + 4) as u16 == coach
        })
    })
}

/// `player` on `day` for the coach `coach` into the search list
/// (`FUN_007635f7`): false when he stands in it already — under any
/// coach — or when the list is full at 50; else the entry goes after the
/// last and the count grows.
pub fn book_search(records: &mut Records, player: u16, day: i16, coach: u16) -> bool {
    let Some(b) = records.block_mut(&format!("{SEARCH_AT:#x}")) else {
        return false;
    };
    let count = usize::try_from(word(b, 0)).unwrap_or(0).min(SEARCH_MOST);
    if (0..count).any(|k| word(b, 2 + k * SEARCH) as u16 == player) || count >= SEARCH_MOST {
        return false;
    }
    let e = 2 + count * SEARCH;
    if b.len() < e + SEARCH {
        return false;
    }
    put16(b, e, player as i16);
    put16(b, e + 2, day);
    put16(b, e + 4, coach as i16);
    put16(b, 0, count as i16 + 1);
    true
}

/// The friendlies the coach arranges (`CNationalFreundschaftsspiel`):
/// three slots, one per friendly day of the year.
pub const FRIENDLY_SLOTS: usize = 3;
/// The national coaches' friendly records: the `(coach - 1)`-th of the
/// four blocks at `0xa55978`, the coach's number read off his team's
/// block (`FUN_0063b3c2`, `FUN_0063b488` and `FUN_0063b598` all stop at a
/// 0 there).  The block's data holds three slots of three six-byte
/// candidates from +0, a slot every `0x12` (what `FUN_0063b3c2` copies);
/// the entry booked per slot at +0x36, which `FUN_0063b510` writes back
/// on OK; and the played scores as u32 at +0x44, four past the slot.
const FRIENDLY_RECORDS: u32 = 0xa55978;
const FRIENDLY_CANDIDATES: usize = 0x0;
const FRIENDLY_CAND_SLOT: usize = 0x12;
const FRIENDLY_BOOKED: usize = 0x36;
const FRIENDLY_SCORES: usize = 0x44;
const FRIENDLY_PICK: usize = 6;
/// What a slot's score holds while it was not played (`FUN_0063b598`):
/// 0xff in its low byte.
const NO_SCORE: u8 = 0xff;

/// One candidate or booked friendly, the six bytes the record keeps
/// (`FUN_0063b3c2` and `FUN_0063b488` copy them whole): the land at byte
/// 0 — 0 for no opponent —, the team behind the name at +2, 200 for the
/// national team, and two bytes at +4 the dialog never reads.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct FriendlyPick(pub [u8; FRIENDLY_PICK]);

impl FriendlyPick {
    /// The land the opponent plays for, 0 for no one.
    pub fn land(&self) -> u8 {
        self.0[0]
    }

    /// His team's number behind the name, 200 the national team.
    pub fn team(&self) -> i16 {
        i16::from_le_bytes([self.0[2], self.0[3]])
    }
}

fn friendly_picks(b: &[u8], at: usize) -> [FriendlyPick; FRIENDLY_SLOTS] {
    let mut picks = [FriendlyPick::default(); FRIENDLY_SLOTS];
    for (k, pick) in picks.iter_mut().enumerate() {
        let at = at + k * FRIENDLY_PICK;
        if let Some(bytes) = b.get(at..at + FRIENDLY_PICK) {
            pick.0.copy_from_slice(bytes);
        }
    }
    picks
}

/// The coach's number in his team's block (`COACH`, read by the record
/// copy's gates): 1 to 4, 0 where the save names no coach.
pub fn coach_number(records: &Records, nation: i16) -> u8 {
    team_block(records, nation).map_or(0, |team| team[COACH])
}

/// The coach's friendly record, if a coach is named and the save keeps
/// the block.
fn friendly_record(records: &Records, nation: i16) -> Option<&[u8]> {
    let coach = usize::from(coach_number(records, nation));
    (coach != 0)
        .then(|| records.block(&format!("{FRIENDLY_RECORDS:#x}[{}]", coach - 1)))
        .flatten()
}

/// The candidates the dialog offers its three slots (`FUN_0063b3c2`):
/// three six-byte picks per slot out of the record — none for a coach
/// the record does not name.
pub fn friendly_candidates(records: &Records, nation: i16) -> [[FriendlyPick; FRIENDLY_SLOTS]; FRIENDLY_SLOTS] {
    let mut slots = [[FriendlyPick::default(); FRIENDLY_SLOTS]; FRIENDLY_SLOTS];
    if let Some(b) = friendly_record(records, nation) {
        for (k, slot) in slots.iter_mut().enumerate() {
            *slot = friendly_picks(b, FRIENDLY_CANDIDATES + k * FRIENDLY_CAND_SLOT);
        }
    }
    slots
}

/// What stands booked per slot today (`FUN_0063b488`'s copy).
pub fn friendly_booked(records: &Records, nation: i16) -> [FriendlyPick; FRIENDLY_SLOTS] {
    friendly_record(records, nation).map_or([FriendlyPick::default(); FRIENDLY_SLOTS], |b| friendly_picks(b, FRIENDLY_BOOKED))
}

/// OK's write-back (`FUN_0063b510`): the three entries as the dialog
/// holds them, into the record's +0x36 — even one the coach spun away
/// from, which the dialog only cleared on screen.
pub fn set_friendly_booked(records: &mut Records, nation: i16, booked: &[FriendlyPick; FRIENDLY_SLOTS]) {
    let coach = usize::from(coach_number(records, nation));
    if coach == 0 {
        return;
    }
    let Some(b) = records.block_mut(&format!("{FRIENDLY_RECORDS:#x}[{}]", coach - 1)) else {
        return;
    };
    for (k, pick) in booked.iter().enumerate() {
        let at = FRIENDLY_BOOKED + k * FRIENDLY_PICK;
        if at + FRIENDLY_PICK <= b.len() {
            b[at..at + FRIENDLY_PICK].copy_from_slice(&pick.0);
        }
    }
}

/// The slot's score once played (`FUN_0063b598`): none while its low
/// byte stands 0xff or the record names no coach; else the two bytes.
pub fn friendly_score(records: &Records, nation: i16, slot: usize) -> Option<(u8, u8)> {
    let at = FRIENDLY_SCORES + 4 * (slot + 1);
    let raw = friendly_record(records, nation)?.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().unwrap()))?;
    (raw as u8 != NO_SCORE).then(|| (raw as u8, (raw >> 8) as u8))
}

/// The three friendly dates of the year (`FUN_0062ab93`): the first
/// three days of the calendar's international row whose flag is the
/// friendly flag, in their order.
pub fn friendly_dates(calendar: &Calendar) -> [usize; FRIENDLY_SLOTS] {
    let mut days = [0; FRIENDLY_SLOTS];
    let mut found = 0;
    for day in 0..crate::calendar::DAYS {
        if found == FRIENDLY_SLOTS {
            break;
        }
        if calendar.entry(INTERNATIONAL_ROW, day) & 0x7f00_0000 == 0x0400_0000 {
            days[found] = day;
            found += 1;
        }
    }
    days
}

/// The coach's lists of the best by position, `0xa55e76` in his record
/// (`FUN_0069d3dd` writes them, `FUN_0069d359` reads them): ten
/// positions of `0x78` bytes, fifteen entries of eight in each — the
/// player's id, his club's country at +2 and number at +4, his strength
/// on the position at +6 (`FUN_006a144e`).
const BESTS: usize = 0xa55e76 - 0xa55998;
const BESTS_GROUP: usize = 0x78;
const BESTS_ENTRY: usize = 8;
const BESTS_SLOTS: usize = 15;
const BESTS_POSITIONS: usize = 10;
/// A list counts its fourteen best; the fifteenth slot holds the last
/// pushed out, and a newcomer must beat him (`FUN_00427494`).
const BESTS_KEPT: usize = 14;
/// The picker's bests list shows the first ten of the group
/// (`FUN_0051c33f`).
pub const BESTS_SHOWN: usize = 10;
/// R+0x26f and R+0x271 bit 1 (L+0xb3, L+0xb6): what bars him from the
/// national team's lists, its meaning not traced.
const NO_NATIONAL: u8 = 2;

/// One entry of a bests list.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Best {
    pub id: u16,
    pub country: u8,
    pub number: u16,
    pub strength: i16,
}

/// The four human coaches' lists the week's market fills
/// (`FUN_0042958d`'s locals at -0x1410, -0x150 and -0x100): a nation
/// their coach's number — the first of the 32 bytes from `DAT_00b5d17a`,
/// the later coach of a nation winning —, each coach his ten positions'
/// lists and counts, empty every week.
pub struct Bests {
    coach: [u8; NATIONS],
    lists: [[[Best; BESTS_SLOTS]; BESTS_POSITIONS]; 4],
    counts: [[usize; BESTS_POSITIONS]; 4],
}

impl Bests {
    pub fn new(records: &Records) -> Self {
        let mut coach = [0; NATIONS];
        for k in 0..4 {
            let nation = usize::from(records.globals.get::<u8>(KEY_NATION + (k + 1) * KEY));
            if nation != 0 {
                if let Some(c) = coach.get_mut(nation) {
                    *c = k as u8 + 1;
                }
            }
        }
        Bests {
            coach,
            lists: [[[Best::default(); BESTS_SLOTS]; BESTS_POSITIONS]; 4],
            counts: [[0; BESTS_POSITIONS]; 4],
        }
    }

    /// A club's squad, last of its week's business (`FUN_00427494`):
    /// each player of a coached nation not barred goes into his coach's
    /// list of his main position while it counts under fourteen or he
    /// beats the fifteenth slot, behind every one as strong as he is.
    pub fn offer(&mut self, records: &Records, pitch: &crate::lineup::Tables, (country, number): (u16, u16)) {
        let Some(team) = records.team(country, number) else { return };
        for id in team.players() {
            let Some(record) = records.player(id) else { continue };
            if record.retiring() & NO_NATIONAL != 0 {
                continue;
            }
            let Some(&coach) = self.coach.get(usize::from(record.nation())).filter(|&&c| c != 0) else {
                continue;
            };
            let position = record.positions()[0];
            if !(1..=BESTS_POSITIONS as u8).contains(&position) {
                continue;
            }
            let player = load::player(records, record);
            let strength = pitch.strength_at(&player, load::fitness(record), position) as i16;
            let (k, p) = (usize::from(coach) - 1, usize::from(position) - 1);
            let (list, count) = (&mut self.lists[k][p], &mut self.counts[k][p]);
            if *count >= BESTS_KEPT && list[BESTS_KEPT].strength >= strength {
                continue;
            }
            let mut at = *count;
            while at > 0 && list[at - 1].strength < strength {
                list[at] = list[at - 1];
                at -= 1;
            }
            list[at] = Best { id, country: country as u8, number, strength };
            if *count < BESTS_KEPT {
                *count += 1;
            }
        }
    }

    /// The lists into the coaches' records (`FUN_0042958d`'s last loop,
    /// `FUN_0069d3dd`): for each human with a nation, the list and the
    /// record of the coach his nation's team names, none where it names
    /// none.
    pub fn store(&self, records: &mut Records) {
        for k in 0..4 {
            let nation = records.globals.get::<u8>(KEY_NATION + (k + 1) * KEY);
            if nation == 0 {
                continue;
            }
            let coach = usize::from(coach_number(records, i16::from(nation)));
            if !(1..=4).contains(&coach) {
                continue;
            }
            let Some(b) = records.block_mut(&format!("{FRIENDLY_RECORDS:#x}[{}]", coach - 1)) else {
                continue;
            };
            if b.len() < BESTS + BESTS_POSITIONS * BESTS_GROUP {
                continue;
            }
            for (p, list) in self.lists[coach - 1].iter().enumerate() {
                for (j, e) in list.iter().enumerate() {
                    let at = BESTS + p * BESTS_GROUP + j * BESTS_ENTRY;
                    b[at..at + 2].copy_from_slice(&e.id.to_le_bytes());
                    b[at + 2] = e.country;
                    b[at + 3] = 0;
                    b[at + 4..at + 6].copy_from_slice(&e.number.to_le_bytes());
                    b[at + 6..at + 8].copy_from_slice(&e.strength.to_le_bytes());
                }
            }
        }
    }
}

/// A group's list as the coach's record keeps it, all fifteen slots;
/// empty for a group outside 1 to 10 or a coach the team does not name
/// (`FUN_0069d359` zeroing its copy).
pub fn bests(records: &Records, nation: i16, group: i32) -> Vec<Best> {
    let coach = usize::from(coach_number(records, nation));
    let Some(b) = (1..=4).contains(&coach).then(|| records.block(&format!("{FRIENDLY_RECORDS:#x}[{}]", coach - 1))).flatten() else {
        return Vec::new();
    };
    let Some(p) = usize::try_from(group).ok().filter(|g| (1..=BESTS_POSITIONS).contains(g)).map(|g| g - 1) else {
        return Vec::new();
    };
    (0..BESTS_SLOTS)
        .filter_map(|j| {
            let at = BESTS + p * BESTS_GROUP + j * BESTS_ENTRY;
            let e = b.get(at..at + BESTS_ENTRY)?;
            Some(Best {
                id: u16::from_le_bytes([e[0], e[1]]),
                country: e[2],
                number: u16::from_le_bytes([e[4], e[5]]),
                strength: i16::from_le_bytes([e[6], e[7]]),
            })
        })
        .collect()
}

/// The days still to come holding an international window
/// (`FUN_0062abfe`): from the day after today to the year's end, those
/// whose flag is one of the window flags — at most eight — kept as the
/// row has them, its low six bits the friendly slot or the match.
pub fn upcoming_days(calendar: &Calendar, today: usize) -> Vec<(i16, u32)> {
    ((today + 1)..crate::calendar::DAYS)
        .filter_map(|day| {
            let flag = calendar.entry(INTERNATIONAL_ROW, day);
            WINDOW_FLAGS.contains(&(flag & 0x7f00_0000)).then(|| (day as i16, flag))
        })
        .take(8)
        .collect()
}

/// The international dates the save keeps (`0x1ba07c0`): six entries of
/// `0xda` bytes each, a count of nations at +0 (at most 0x40) and those
/// nations as u16 from +2; the played and scheduled pairings from +0x9e,
/// ten six-byte columns of three pairs — every byte an index into the
/// entry's nations (`FUN_006b8149`).
const DATE_ENTRIES: u32 = 0x1ba07c0;
const DATE_ENTRY: usize = 0xda;
const DATE_NATIONS: usize = 2;
const DATE_PAIRS: usize = 0x9e;
const DATE_ENTRY_MOST: usize = 6;
const DATE_NATIONS_MOST: usize = 0x40;

/// The index of the date entry naming `nation` (`OnInit`'s scan of the
/// six), none when no entry holds it.
pub fn date_entry(records: &Records, nation: i16) -> Option<usize> {
    records.block(&format!("{DATE_ENTRIES:#x}")).and_then(|b| {
        (0..DATE_ENTRY_MOST).find(|&idx| {
            let Some(e) = b.get(idx * DATE_ENTRY..idx * DATE_ENTRY + DATE_ENTRY) else {
                return false;
            };
            let count = usize::try_from(word(e, 0)).unwrap_or(0).min(DATE_NATIONS_MOST);
            (0..count).any(|k| word(e, DATE_NATIONS + 2 * k) == nation)
        })
    })
}

/// The pairings in one column of the entry's pair rows (`FUN_006b8149`):
/// its three pairs of nations, a pair dropped when an index points past
/// the entry's count.
pub fn international_pairs(records: &Records, entry: usize, column: usize) -> Vec<(i16, i16)> {
    (0..3).filter_map(|k| international_pair(records, entry, column, k)).collect()
}

/// The `k`-th pair of one column (`FUN_006b8149`), none when an index
/// points past the entry's count.
fn international_pair(records: &Records, entry: usize, column: usize, k: usize) -> Option<(i16, i16)> {
    let e = records.block(&format!("{DATE_ENTRIES:#x}"))?.get(entry * DATE_ENTRY..entry * DATE_ENTRY + DATE_ENTRY)?;
    let count = usize::try_from(word(e, 0)).unwrap_or(0).min(DATE_NATIONS_MOST);
    let at = DATE_PAIRS + column * 6 + k * 2;
    let (a, b) = (usize::from(*e.get(at)?), usize::from(*e.get(at + 1)?));
    (a < count && b < count).then(|| (word(e, DATE_NATIONS + 2 * a), word(e, DATE_NATIONS + 2 * b)))
}

/// The qualifiers' calendar every group copies to its +0x9e
/// (`DAT_008a32c0`, `FUN_006b7cf3`): ten matchdays of three pairs, each
/// a pair of the group's slots.
const QUALIFIER_SCHEDULE: [u8; 0x3c] = [
    0, 1, 2, 3, 4, 5, 1, 2, 3, 4, 5, 0, 0, 2, 3, 5, 1, 4, 1, 5, 2, 4, 3, 0, 0, 4, 2, 5, 3, 1, //
    1, 0, 3, 2, 5, 4, 2, 1, 4, 3, 0, 5, 2, 0, 5, 3, 4, 1, 5, 1, 4, 2, 0, 3, 4, 0, 5, 2, 1, 3,
];
/// The tournaments' hosts by year (`DAT_00ae6298[(year % 100) / 2]`).
const HOSTS_AT: usize = 0xae6298;
/// The European ranking the pots come from (`DAT_00b5d1a8`, 0x24 a row):
/// its first twelve, the next twelve and the last thirteen
/// (`FUN_0067bce4` with 6, 4 and 3).
const RANKING_AT: usize = 0xb5d1a8;
const RANKING_ROW: usize = 0x24;
const POTS: [(usize, usize); 3] = [(0, 0xc), (0xc, 0x18), (0x18, 0x25)];
/// The tournament's knockout round, none till it starts (`DAT_00b5dfc0`).
const KNOCKOUT_ROUND: usize = 0xb5dfc0;
const SEASON_AT: usize = 0xb5cbc8;
/// A group's results from +0xe, six rows of six four-byte cells, 0xff
/// while unplayed (`FUN_006b7cb3`).
const GROUP_RESULTS: usize = 0xe;
const GROUP_RESULTS_LEN: usize = 0x90;
const GROUP_SIZE: usize = 6;
const GROUP_RESULT_ROW: usize = 0x18;
const GROUP_MATCHDAY: usize = 6;
/// The first season's qualifiers played at once (`FUN_0067c02f`'s odd
/// year): five matchdays, by the goals of `DAT_008a3338` — a row by the
/// home nation's strength byte halved, up to 6, a cell by the away
/// nation's: the home goals' range and the away goals', then the home
/// goals' least and the away goals'; past seven goals in all the fewer
/// are taken off the more.
const FIRST_MATCHDAYS: usize = 5;
const FIRST_LEVELS: usize = 7;
const FIRST_GOALS_MOST: i16 = 7;
const FIRST_GOALS: [[[i16; 4]; FIRST_LEVELS]; FIRST_LEVELS] = [
    [[3, 2, 0, 0], [3, 3, 0, 0], [3, 3, 0, 0], [2, 4, 0, 0], [2, 2, 0, 1], [2, 3, 0, 2], [2, 3, 0, 3]],
    [[4, 2, 0, 0], [3, 2, 0, 0], [3, 3, 0, 0], [3, 3, 0, 0], [3, 3, 0, 1], [3, 3, 0, 2], [2, 3, 0, 3]],
    [[5, 3, 0, 0], [4, 2, 0, 0], [3, 2, 0, 0], [3, 3, 0, 0], [3, 4, 0, 0], [3, 4, 0, 1], [2, 3, 0, 2]],
    [[5, 2, 1, 0], [5, 2, 0, 0], [4, 2, 0, 0], [3, 2, 0, 0], [3, 3, 0, 0], [3, 3, 0, 1], [3, 3, 0, 2]],
    [[5, 2, 2, 0], [5, 2, 1, 0], [5, 3, 0, 0], [4, 2, 0, 0], [3, 2, 0, 0], [3, 2, 0, 1], [3, 3, 0, 1]],
    [[5, 2, 2, 0], [5, 2, 2, 0], [5, 2, 1, 0], [5, 3, 1, 0], [4, 2, 0, 0], [4, 2, 0, 0], [3, 3, 0, 0]],
    [[4, 1, 3, 0], [4, 2, 3, 0], [5, 2, 2, 0], [5, 3, 2, 0], [5, 3, 1, 0], [4, 2, 0, 0], [4, 2, 0, 0]],
];

/// The qualifying groups drawn at the turn of an even year
/// (`FUN_0067c02f`, the new season's block of `FUN_006da3a9`): from the
/// second season on the odd years keep theirs. The tournament two years
/// on has its host left out (`DAT_00ae6298[((year + 2) % 100) / 2]`); the
/// six groups start empty with their calendar, and the slots fill in turn
/// — slot k is group k mod 6, place k / 6: first the European nations the
/// humans coach (`FUN_0067c602`, the manager's +0x17e6) drawn among
/// themselves, then the ranking's first twelve, its next twelve and its
/// last thirteen, each drawn at random and the drawn one's place taken by
/// the pot's last (`FUN_0067bf0f`). Each group then closes up its empty
/// places and counts the rest (`FUN_006b82f7`), and the knockout round
/// stands at none. The first season (`DAT_00b5cbc8` up to 1, a new
/// game's calculation) draws even in an odd year: the qualifiers of the
/// coming year's tournament, its host the one left out, and every group
/// plays its first five matchdays at once by the nations' strength
/// (`FIRST_GOALS`): each pair of the calendar whose slots both hold a
/// nation, the home goals drawn before the away goals, and past seven
/// goals in all the fewer taken off the more and set to none; the result
/// goes to the cell of the two nations' places (`FUN_006b81fd`).
pub fn draw_qualifiers(records: &mut Records, european: &[bool], random: &mut crate::random::Random) {
    let year = i32::from(records.globals.start_year());
    let odd = year % 2 != 0;
    if records.globals.get::<i16>(SEASON_AT) > 1 && odd {
        return;
    }
    let ahead = if odd { 1 } else { 2 };
    let host = i16::from(records.countries.get::<u8>(HOSTS_AT + usize::try_from((year + ahead) % 100 / 2).unwrap_or(0)));
    let strength: Vec<u8> = (0..NATIONS).map(|n| records.countries.get::<u8>(NATION_STRENGTH + n)).collect();
    let level = |n: i16| usize::from(usize::try_from(n).ok().and_then(|n| strength.get(n)).copied().unwrap_or(0) >> 1).min(FIRST_LEVELS - 1);
    records.globals.put::<u16>(KNOCKOUT_ROUND, 0xffff);
    let mut humans: Vec<i16> = records
        .managers
        .iter()
        .take(usize::from(records.globals.humans()))
        .map(|m| m.national_team())
        .filter(|&n| n != 0 && n != host && usize::try_from(n).ok().and_then(|n| european.get(n)).copied().unwrap_or(false))
        .collect();
    let mut pots: Vec<Vec<i16>> = POTS
        .iter()
        .map(|&(from, to)| {
            (from..to)
                .map(|row| records.globals.get::<i16>(RANKING_AT + row * RANKING_ROW))
                .filter(|&n| n != 0 && n != host && !humans.contains(&n))
                .collect()
        })
        .collect();
    let Some(groups) = records.block_mut(&format!("{DATE_ENTRIES:#x}")) else {
        return;
    };
    for g in 0..QUALIFYING_GROUPS {
        let Some(e) = groups.get_mut(g * DATE_ENTRY..(g + 1) * DATE_ENTRY) else {
            return;
        };
        e.fill(0);
        put16(e, 0, GROUP_SIZE as i16);
        e[GROUP_RESULTS..GROUP_RESULTS + GROUP_RESULTS_LEN].fill(0xff);
        e[DATE_PAIRS..DATE_PAIRS + QUALIFIER_SCHEDULE.len()].copy_from_slice(&QUALIFIER_SCHEDULE);
    }
    let mut slot = 0;
    for (k, pot) in pots.iter_mut().enumerate() {
        while !pot.is_empty() || (k == 0 && !humans.is_empty()) {
            let from = if humans.is_empty() { &mut *pot } else { &mut humans };
            let nation = from.swap_remove(random.below(from.len() as u32) as usize);
            // A place past the sixth runs into the results, as there.
            let at = (slot % QUALIFYING_GROUPS) * DATE_ENTRY + DATE_NATIONS + (slot / QUALIFYING_GROUPS) * 2;
            if let Some(w) = groups.get_mut(at..at + 2) {
                w.copy_from_slice(&nation.to_le_bytes());
            }
            slot += 1;
        }
    }
    for g in 0..QUALIFYING_GROUPS {
        let e = &mut groups[g * DATE_ENTRY..(g + 1) * DATE_ENTRY];
        let count = usize::try_from(word(e, 0)).unwrap_or(0);
        let kept: Vec<i16> = (0..count).map(|k| word(e, DATE_NATIONS + 2 * k)).filter(|&n| n != 0).collect();
        for (k, &n) in kept.iter().enumerate() {
            put16(e, DATE_NATIONS + 2 * k, n);
        }
        put16(e, 0, kept.len() as i16);
        for k in kept.len()..GROUP_SIZE {
            put16(e, DATE_NATIONS + 2 * k, 0);
        }
        if !odd {
            continue;
        }
        let place = |e: &[u8], n: i16| (0..kept.len()).find(|&k| word(e, DATE_NATIONS + 2 * k) == n).unwrap_or(0);
        for pair in QUALIFIER_SCHEDULE[..FIRST_MATCHDAYS * GROUP_MATCHDAY].chunks(2) {
            let (home, away) = (word(e, DATE_NATIONS + 2 * usize::from(pair[0])), word(e, DATE_NATIONS + 2 * usize::from(pair[1])));
            if home == 0 || away == 0 {
                continue;
            }
            let [home_range, away_range, home_least, away_least] = FIRST_GOALS[level(home)][level(away)];
            let mut goals = random.below(home_range as u32) as i16 + home_least;
            let mut against = random.below(away_range as u32) as i16 + away_least;
            if goals + against > FIRST_GOALS_MOST {
                if against < goals {
                    goals -= against;
                    against = 0;
                } else {
                    against -= goals;
                    goals = 0;
                }
            }
            let at = GROUP_RESULTS + place(e, home) * GROUP_RESULT_ROW + place(e, away) * 4;
            e[at..at + 4].copy_from_slice(&[goals as u8, against as u8, 0, 0]);
        }
    }
}

/// The qualifiers' matchday behind which the tournament is drawn: the
/// tenth, the last of the odd year's five.
const LAST_QUALIFIER: i32 = 9;
/// The tournament's calendar every group copies to its +0x9e
/// (`DAT_008a32fc`, just behind the qualifiers'): three matchdays of two
/// pairs of the group's four slots, the rest nought.
const TOURNAMENT_SCHEDULE: [u8; 0x3c] = {
    let head = [0, 1, 2, 3, 0, 0, 1, 2, 3, 0, 0, 0, 0, 2, 1, 3];
    let mut schedule = [0; 0x3c];
    let mut k = 0;
    while k < head.len() {
        schedule[k] = head[k];
        k += 1;
    }
    schedule
};
/// A tournament's group: four nations (`FUN_006b7cb3(4)`).
const TOURNAMENT_GROUP: usize = 4;
/// A world cup's pots of the other continents (`FUN_0067bdb6`): the
/// nation kind (`DAT_00ae5678`) and how many it sends, in the order they
/// are filled. The places take from them in another: the winners' and
/// the first kind's, the runners-up's, then the kinds 2, 4, 3 and 5.
const WORLD_POTS: [(u8, usize); 5] = [(1, 5), (2, 3), (3, 5), (4, 4), (5, 1)];
/// How many the winners' and runners-up's pots hold together with the best
/// third-placed: a world cup's fourteen European nations, a European
/// championship's sixteen.
const WORLD_EUROPEANS: usize = 14;
const CHAMPIONSHIP_NATIONS: usize = 16;
/// The worst of a nation another continent may send (`DAT_00ae6223`
/// above it).
const WORLD_WEAKEST: u8 = 2;
/// What a human coach's nation that qualifies earns him (`FUN_006dd987`
/// with 100, the manager object's +0xd0).
const QUALIFIED_MARKS: i32 = 100;
/// The knockout ties the draw clears (`0x1ba13cc`, 0xd2 bytes) and the
/// list it empties at `0xb1ea14` (`FUN_006b8821`, 0xb00 bytes).
const KNOCKOUT_BYTES: usize = 0xd2;
const TOURNAMENT_LIST: (usize, usize) = (0xb1ea14, 0xb00);

/// The half week whose tick names the tournament's squads, in a season
/// that starts in an odd year (`FUN_006da3a9` state 4 at 0x6dad7c, with
/// `FUN_0067bbc7`'s test inline).
pub const SQUADS_HALF_WEEK: u16 = 0x5e;
/// The least a tournament's squad holds at each main position before it
/// travels, 22 in all (`DAT_008774cc`, `FUN_0042c728`).
const TOURNAMENT_LEAST: [usize; 11] = [0, 3, 2, 5, 1, 1, 1, 1, 1, 2, 5];
/// The days of the season a call to the tournament holds a man from his
/// club, counted to (`FUN_006bcc7b`'s `0x16d` less today).
const SEASON_DAYS: i32 = 0x16d;
/// Why a man is away: called to his nation (2, from his club), or kept
/// by his club's match still to come (4, from his nation).
const AWAY_CALLED: u8 = 2;
const AWAY_CLUB_PLAYS: u8 = 4;
/// The national shirt numbers each main position takes first, two each
/// from the keeper's (`DAT_008a66ca`, read at position × 2), and the
/// numbers whose being taken skips them (`DAT_008a66ac`, three each from
/// the keeper's, of which the first two are read).
const SHIRT_FIRST: [u8; 22] = [0, 0, 1, 12, 5, 14, 4, 16, 2, 13, 3, 19, 8, 15, 7, 17, 6, 18, 10, 20, 9, 11];
const SHIRT_SKIP: [u8; 30] = [
    1, 21, 30, 5, 22, 23, 4, 6, 14, 2, 13, 15, 3, 12, 16, 8, 18, 25, 7, 17, 24, 19, 28, 27, 10, 26, 20, 9, 11, 29,
];
/// The shirt numbers drawn for the rest, 1 to 22.
const SHIRTS_DRAWN: u32 = 0x16;

/// The tournament's squads (`FUN_006ba863`), as the half week ticks to
/// [`SQUADS_HALF_WEEK`] in a season that starts in an odd year: the
/// tournament's groups — eight in a world cup's year (`FUN_0067bb89`),
/// else four — each of its four nations in turn names its squad
/// ([`tournament_squad`]), holds its men away ([`hold_squad`]) and numbers
/// their shirts ([`number_shirts`]); then any match still to come counts
/// as this week's (`DAT_00b5dfc4`). The humans' part before — a human
/// coaching a nation of the tournament marked (`0x1ba43b8`), the national
/// jobs offered to the others (`FUN_006ba743`, event 0xc2) and event 0xc3
/// to a human whose nation plays — is not built.
pub fn tournament_squads(records: &mut Records, data: &crate::data::Data, random: &mut crate::random::Random) {
    let year = i32::from(records.globals.start_year());
    let groups = if matches!(year % 4, 0 | 1) { TOURNAMENT_GROUPS } else { TOURNAMENT_GROUPS / 2 };
    let nations: Vec<i16> = {
        let Some(block) = records.block(&format!("{DATE_ENTRIES:#x}")) else { return };
        (0..groups)
            .flat_map(|g| (0..TOURNAMENT_GROUP).map(move |k| (QUALIFYING_GROUPS + g) * DATE_ENTRY + DATE_NATIONS + 2 * k))
            .filter_map(|at| block.get(at..at + 2).map(|w| i16::from_le_bytes([w[0], w[1]])))
            .collect()
    };
    let men = crate::internationals::club_men(records);
    let tables = (&data.rules.contract, &data.rules.value);
    for nation in nations {
        tournament_squad(records, nation, &men, tables, random);
        let squad = squad_ids(records, nation);
        hold_squad(records, &squad);
        number_shirts(records, &squad, random);
    }
    records.globals.put::<i32>(ANY_DAY_AHEAD, 1);
}

/// A nation's squad for the tournament (`FUN_006bbad7`), unless a human
/// coaches it: named anew from its lists the tournament's way
/// (`FUN_006bc85c` with 1), and when it holds fewer than 22, each main
/// position short of its least ([`TOURNAMENT_LEAST`]) takes new men
/// ([`crate::newplayer::for_nation`], `FUN_0042c728`) as long as the
/// squad has room.
fn tournament_squad(
    records: &mut Records,
    nation: i16,
    men: &[u16],
    tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
    random: &mut crate::random::Random,
) {
    if !(1..NATIONS as i16).contains(&nation) || crate::statistics::is_human(records, nation as u8, TEAM) {
        return;
    }
    crate::internationals::select_squad(records, nation as usize, men, crate::internationals::Naming::Tournament);
    let mut squad = squad_ids(records, nation);
    if squad.len() >= SQUAD_MOST {
        return;
    }
    let position_of = |records: &Records, id: u16| records.player(id).map_or(0, |p| usize::from(p.positions()[0]));
    for position in 1..=10 {
        let have = squad.iter().filter(|&&id| position_of(records, id) == position).count();
        for _ in have..TOURNAMENT_LEAST[position] {
            if let Some(id) = crate::newplayer::for_nation(records, nation as u8, position as u8, tables, random) {
                call_up(&mut squad, records, id);
            }
        }
    }
    set_squad(records, nation, &squad);
}

/// A tournament squad's men held away (`FUN_006bcc7b`): one whose club
/// has its next match still ahead (the club's +0xb44, a team's next day;
/// none for a club abroad) is kept from his nation till the day after
/// it, every other is away from his club for the rest of the season
/// (`FUN_006fe907`, which leaves a longer absence of the kind alone).
fn hold_squad(records: &mut Records, squad: &[u16]) {
    let today = i32::from(records.globals.get::<i16>(0xb5cbd4));
    for &id in squad {
        let Some(p) = records.player(id) else { continue };
        let [country, number] = p.club();
        // A club of the countries played or kept loads its team's next
        // day; one abroad (`FUN_0063d5fa`) leaves it nought.
        let next = match records.countries.kind(usize::from(country)) {
            1 | 2 if country != 0 => {
                records.team(u16::from(country), u16::from(number)).map_or(0, |t| i32::from(t.next_day()))
            }
            _ => 0,
        };
        let ahead = if next > today { next - today + 1 } else { 0 };
        let (days, reason, national) =
            if ahead < 1 { (SEASON_DAYS - today, AWAY_CALLED, false) } else { (ahead, AWAY_CLUB_PLAYS, true) };
        let globals = &records.globals;
        let to = crate::medical::date_in(globals, days);
        let Some(p) = records.player(id) else { continue };
        let held = if national { p.national_to() } else { p.away_to() };
        if load::days_to(globals, held) > days {
            continue;
        }
        let Some(p) = records.player_mut(id) else { continue };
        if national {
            p.set_national_to(to);
            p.put::<u8>(NATIONAL_AWAY_KIND, p.get::<u8>(NATIONAL_AWAY_KIND) & 0xf0 | reason);
        } else {
            p.set_away_to(to);
            p.set_away_kind(p.away_kind() & 0xf0 | reason);
        }
    }
}

/// A national squad's shirt numbers (`FUN_006d9a04`): all cleared; by
/// main position from the keepers, the strongest first, the first two
/// of each position take its two numbers ([`SHIRT_FIRST`]) unless the
/// number [`SHIRT_SKIP`] puts beside each is taken; the rest, in the
/// squad's order, draw one of 1 to 22 and take the next free one from
/// it, round past 22 to 1, when it is taken.
fn number_shirts(records: &mut Records, squad: &[u16], random: &mut crate::random::Random) {
    for &id in squad {
        if let Some(p) = records.player_mut(id) {
            p.put::<u8>(NATIONAL_SHIRT, 0);
        }
    }
    // His main position and strength (the handle's +3 and +2).
    let position = |records: &Records, id: u16| records.player(id).map_or((0, 0), |p| (p.positions()[0], p.strength()));
    let mut order: Vec<u16> = Vec::new();
    for main in 1..=10u8 {
        let from = order.len();
        order.extend(squad.iter().copied().filter(|&id| position(records, id).0 == main));
        for a in from..order.len().saturating_sub(1) {
            for b in a + 1..order.len() {
                if position(records, order[a]).1 < position(records, order[b]).1 {
                    order.swap(a, b);
                }
            }
        }
    }
    let mut taken = [false; 100];
    let (mut current, mut k) = (0u8, 0usize);
    for &id in &order {
        let main = position(records, id).0;
        if main != current {
            current = main;
            k = 0;
        }
        let row = usize::from(main) - 1;
        while k < 2 && taken[usize::from(SHIRT_SKIP[row * 3 + k])] {
            k += 1;
        }
        if k < 2 {
            let shirt = SHIRT_FIRST[usize::from(main) * 2 + k];
            if let Some(p) = records.player_mut(id) {
                p.put::<u8>(NATIONAL_SHIRT, shirt);
            }
            taken[usize::from(shirt)] = true;
            k += 1;
        }
    }
    for &id in squad {
        if records.player(id).is_none_or(|p| p.get::<u8>(NATIONAL_SHIRT) != 0) {
            continue;
        }
        let mut shirt = random.below(SHIRTS_DRAWN) as usize + 1;
        let mut steps = 0;
        while taken[shirt] && steps < SHIRTS_DRAWN {
            shirt += 1;
            steps += 1;
            if shirt > SHIRTS_DRAWN as usize {
                shirt = 1;
            }
        }
        if let Some(p) = records.player_mut(id) {
            p.put::<u8>(NATIONAL_SHIRT, shirt as u8);
        }
        taken[shirt] = true;
    }
}

/// The internationals' turn at the matchday's end (`FUN_0062f34f`, from
/// `FUN_007108d3` at 0x712aa0 with the day): on a qualifiers' day of the
/// international row whose matchday — the slot, five on in an odd year
/// (`FUN_0067d772`) — is the last, the tournament is drawn, and every
/// national team notes its next match anew (`FUN_007108c2` over the
/// nations, `FUN_0062c90e`); on a tournament's day of a year that plays
/// one (`FUN_0067bbed`, the start year odd) a world cup's third group
/// matchday closes its groups ([`close_world_cup_groups`]) and the last
/// sixteen's, the quarter-finals' and the semi-finals' days close their
/// rounds ([`close_last_sixteen`], [`close_quarter_finals`],
/// [`close_semi_finals`]). The tournament's other days (`FUN_0067f215`,
/// the final's and on, a
/// European championship's `FUN_0067f771` and on), the windows of events
/// 0xad and 0xc9, the cup results block's marks (`0xa3b4f4`, `0xa3b4f0`)
/// and the letter to a human whose nation stays at home (`FUN_005f0832`)
/// are not built.
pub fn tournament_day(records: &mut Records, data: &crate::data::Data, day: usize, random: &mut crate::random::Random) {
    let entry = data.calendar.entry(INTERNATIONAL_ROW, day);
    let year = i32::from(records.globals.start_year());
    match entry & 0x7f00_0000 {
        QUALIFIER_FLAG if (entry & 0x3f) as i32 + year % 2 * 5 == LAST_QUALIFIER => {
            draw_tournament(records, &data.rules.pitch.european, &data.world.nation_kinds, random);
            note_next_matches(records, &data.calendar, day);
        }
        // A world cup's year (`FUN_0067bb89`) among the odd ones.
        TOURNAMENT_FLAG if year % 2 == 1 && year % 4 == 1 && entry & 0x3f == WORLD_CUP_GROUPS_END => {
            close_world_cup_groups(records, &data.calendar, day, random);
        }
        TOURNAMENT_FLAG if year % 2 == 1 && year % 4 == 1 && entry & 0x3f == WORLD_CUP_LAST_SIXTEEN_END => {
            close_last_sixteen(records, &data.calendar, day, random);
        }
        TOURNAMENT_FLAG if year % 2 == 1 && year % 4 == 1 && entry & 0x3f == WORLD_CUP_QUARTER_FINAL_END => {
            close_quarter_finals(records, &data.calendar, day, random);
        }
        TOURNAMENT_FLAG if year % 2 == 1 && year % 4 == 1 && entry & 0x3f == WORLD_CUP_SEMI_FINAL_END => {
            close_semi_finals(records, &data.calendar, day, random);
        }
        _ => {}
    }
}

/// The world cup's matchday whose end closes the groups (`FUN_0062f34f`'s
/// case 2).
const WORLD_CUP_GROUPS_END: u32 = 2;
/// The places in the last sixteen each group gives its winner and its
/// runner-up, group by group (`DAT_008a34e0`): a place's half is its tie,
/// an even place its home side (`FUN_0067f08e`).
const LAST_SIXTEEN_PLACES: [u8; 16] = [2, 1, 0, 3, 4, 7, 6, 5, 10, 9, 8, 11, 12, 15, 14, 13];
/// The knockout round the closed groups leave (`FUN_0067f2bb`'s
/// `DAT_00b5dfc0`).
const LAST_SIXTEEN_ROUND: u16 = 4;
/// The world cup's matchday whose end closes the last sixteen
/// (`FUN_0062f34f`'s case 3).
const WORLD_CUP_LAST_SIXTEEN_END: u32 = 3;
/// The places in the quarter-finals each tie of the last sixteen gives its
/// winner, tie by tie (`DAT_008a34f0`), counted as
/// [`LAST_SIXTEEN_PLACES`] from the first tie's home side.
const QUARTER_FINAL_PLACES: [u8; 8] = [16, 18, 17, 19, 22, 20, 23, 21];
/// The knockout round the closed last sixteen leave (`FUN_0067f4ba`'s
/// `DAT_00b5dfc0`).
const QUARTER_FINAL_ROUND: u16 = 5;
/// The world cup's matchday whose end closes the quarter-finals
/// (`FUN_0062f34f`'s case 4).
const WORLD_CUP_QUARTER_FINAL_END: u32 = 4;
/// The places in the semi-finals each quarter-final gives its winner, tie
/// by tie (`DAT_008a34f8`).
const SEMI_FINAL_PLACES: [u8; 4] = [26, 24, 25, 27];
/// The knockout round the closed quarter-finals leave (`FUN_0067f5bd`'s
/// `DAT_00b5dfc0`).
const SEMI_FINAL_ROUND: u16 = 6;
/// The world cup's matchday whose end closes the semi-finals
/// (`FUN_0062f34f`'s case 5).
const WORLD_CUP_SEMI_FINAL_END: u32 = 5;
/// The places in the final each semi-final gives its winner, tie by tie
/// (`DAT_008a34fc`): no match for third place, both losers go home.
const FINAL_PLACES: [u8; 2] = [28, 29];
/// The knockout round the closed semi-finals leave (`FUN_0067f6c6`'s
/// `DAT_00b5dfc0`).
const FINAL_ROUND: u16 = 7;

/// The world cup's groups closed (`FUN_0067f2bb`): each of the eight
/// groups' tables (`FUN_006b7dac`) sends its first two into the last
/// sixteen at their places ([`LAST_SIXTEEN_PLACES`], the land and 200), a
/// human coaching one earning a hundred of the season's marks
/// (`FUN_006dd987`), and sends its third and fourth home
/// ([`out_of_tournament`]); then the sixteen note their next match
/// (`FUN_0067f144(0, 8)`, `FUN_0062c90e`) and the knockout round stands
/// at four. The human coach's referee (`FUN_0067f0f9`) and the record
/// of the nations gone home (`FUN_006414a9`, the table at `0xa7c260`,
/// which no save keeps) are not built.
fn close_world_cup_groups(records: &mut Records, calendar: &Calendar, day: usize, random: &mut crate::random::Random) {
    use crate::statistics::{GroupLine, NationsGroup};
    for g in 0..TOURNAMENT_GROUPS {
        let mut table = NationsGroup::of(records, QUALIFYING_GROUPS + g).map(|group| group.table()).unwrap_or_default();
        table.resize(TOURNAMENT_GROUP, GroupLine::default());
        for (k, line) in table[..2].iter().enumerate() {
            set_knockout_place(records, line.country as u8, LAST_SIXTEEN_PLACES[g * 2 + k]);
            qualified_marks(records, line.country as i16);
        }
        for line in &table[2..] {
            out_of_tournament(records, line.country as i16, random);
        }
    }
    note_tie_sides(records, calendar, day, 0, 8);
    records.globals.put::<u16>(KNOCKOUT_ROUND, LAST_SIXTEEN_ROUND);
}

/// A nation set at its knockout `place` (`FUN_0067f08e`): the place's
/// half is its tie, an even place the home side; the land and 200.
fn set_knockout_place(records: &mut Records, nation: u8, place: u8) {
    let place = usize::from(place);
    let at = KNOCKOUT_TIES + place / 2 * KNOCKOUT_TIE + place % 2 * 4;
    if let Some(side) = records.block_mut(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get_mut(at..at + 4)) {
        side[0] = nation;
        side[2..4].copy_from_slice(&TEAM.to_le_bytes());
    }
}

/// Both sides of `count` ties from `first` note their next match
/// (`FUN_0067f144(first, count)`, `FUN_0062c90e`), the home side first.
fn note_tie_sides(records: &mut Records, calendar: &Calendar, day: usize, first: usize, count: usize) {
    let from = KNOCKOUT_TIES + first * KNOCKOUT_TIE;
    let ties = records.block(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get(from..from + count * KNOCKOUT_TIE)).map(<[u8]>::to_vec).unwrap_or_default();
    for tie in ties.chunks(KNOCKOUT_TIE) {
        for side in [0, 4] {
            note_next_match(records, calendar, i16::from(tie[side]), day);
        }
    }
}

/// The world cup's last sixteen closed (`FUN_0067f4ba`): its eight ties
/// send their winners into the quarter-finals ([`QUARTER_FINAL_PLACES`]),
/// the knockout round then stands at five.
fn close_last_sixteen(records: &mut Records, calendar: &Calendar, day: usize, random: &mut crate::random::Random) {
    close_knockout_ties(records, calendar, day, 0, &QUARTER_FINAL_PLACES, random);
    records.globals.put::<u16>(KNOCKOUT_ROUND, QUARTER_FINAL_ROUND);
}

/// The world cup's quarter-finals closed (`FUN_0067f5bd`): ties 8 to 11
/// send their winners into the semi-finals ([`SEMI_FINAL_PLACES`]), the
/// knockout round then stands at six.
fn close_quarter_finals(records: &mut Records, calendar: &Calendar, day: usize, random: &mut crate::random::Random) {
    close_knockout_ties(records, calendar, day, 8, &SEMI_FINAL_PLACES, random);
    records.globals.put::<u16>(KNOCKOUT_ROUND, SEMI_FINAL_ROUND);
}

/// The world cup's semi-finals closed (`FUN_0067f6c6`): ties 12 and 13
/// (`0x1ba1474`, `0x1ba1482`) send their winners into the final
/// ([`FINAL_PLACES`]) and their losers home, the final's sides note their
/// next match (`FUN_0067f144(0xe, 1)`), the knockout round then stands at
/// seven.
fn close_semi_finals(records: &mut Records, calendar: &Calendar, day: usize, random: &mut crate::random::Random) {
    close_knockout_ties(records, calendar, day, 12, &FINAL_PLACES, random);
    records.globals.put::<u16>(KNOCKOUT_ROUND, FINAL_ROUND);
}

/// The final's tie among the knockout ties (`0x1ba1490`).
pub const FINAL_TIE: u32 = 14;
/// A world champion's man counts the title in his titles' high four bits
/// (`FUN_00704ad1`), a European champion's in the low four
/// (`FUN_00704a7b`).
const WORLD_TITLE: u8 = 0x10;
const EURO_TITLE: u8 = 1;
/// The tournaments' records keep twenty of 0x18 bytes behind their count
/// (`0xb1e650`, `0xb1e832`).
const TOURNAMENTS_KEPT: usize = 20;
const TOURNAMENT_RECORD: usize = 0x18;

/// A tournament's final decided (`FUN_0067e911` on tie 0xe, after both
/// nations' [`book_qualifier`]: `FUN_0067d2ac` in a world cup's year,
/// `FUN_0067d3c3` in a European championship's). Every man of the
/// winner's squad (+0xd nought the home side, `FUN_00419808`) counts the
/// title in his titles (player +0x2a7, `FUN_006bd119`/`FUN_006bd184` over
/// the national club's men); the tournaments' record (the lists block's
/// `0xb1e650` or `0xb1e832`), holding twenty, drops its oldest and
/// takes the year after the start year, next year's host
/// (`DAT_00ae6298`), the final's pairing and the tournament's top scorer
/// — the first of the list at `0xb1ea14`: his names (player +0x1be,
/// +0x1c0), his nation and his goals (`FUN_0067d229`); then both nations
/// go home ([`out_of_tournament`], the home side first). The news
/// (`FUN_006e3530`, event 0x131), the champion's word (`0x1c68592`,
/// `0x1c68590`, which the season's last dump holds nought), the
/// finalists' coaches' titles (`FUN_006b50a4` with 0xb and 0x11, 0xc and
/// 0x10), the human coaches' flags (`FUN_0067e660`) and the mark a
/// human's nation beating Germany in a world cup's final leaves
/// (`FUN_006cbce1`) are not built.
pub fn close_final(records: &mut Records, random: &mut crate::random::Random) {
    use crate::statistics::{EUROS, LISTS, LISTS_AT, WORLD_CUPS};
    let world = matches!(records.globals.start_year() % 4, 0 | 1);
    let at = KNOCKOUT_TIES + FINAL_TIE as usize * KNOCKOUT_TIE;
    let Some(tie) = records.block(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get(at..at + KNOCKOUT_TIE)).map(<[u8]>::to_vec) else {
        return;
    };
    let winner = if tie[0xd] == 0 { tie[0] } else { tie[4] };
    for id in squad_ids(records, i16::from(winner)) {
        if let Some(p) = records.player_mut(id) {
            p.set_titles(p.titles().wrapping_add(if world { WORLD_TITLE } else { EURO_TITLE }));
        }
    }
    let year = i32::from(records.globals.start_year());
    let host = records.countries.get::<u8>(HOSTS_AT + usize::try_from((year + 1) % 100 / 2).unwrap_or(0));
    let scorers = TOURNAMENT_LIST.0 - LISTS_AT;
    let (scorer, nation, goals) =
        records.block(LISTS).and_then(|b| b.get(scorers..scorers + 4)).map_or((0, 0, 0), |e| (u16::from_le_bytes([e[0], e[1]]), e[2], e[3]));
    let names = records.player(scorer).map_or([0, 0], |p| [p.first_name(), p.last_name()]);
    let from = if world { WORLD_CUPS } else { EUROS };
    let Some(list) = records.block_mut(LISTS).and_then(|b| b.get_mut(from..from + 2 + TOURNAMENTS_KEPT * TOURNAMENT_RECORD)) else {
        return;
    };
    let mut count = usize::try_from(i16::from_le_bytes([list[0], list[1]])).unwrap_or(0);
    if count >= TOURNAMENTS_KEPT {
        list.copy_within(2 + TOURNAMENT_RECORD.., 2);
        count = TOURNAMENTS_KEPT - 1;
    }
    let e = &mut list[2 + count * TOURNAMENT_RECORD..2 + (count + 1) * TOURNAMENT_RECORD];
    e[0..2].copy_from_slice(&((year + 1) as i16).to_le_bytes());
    e[2..4].copy_from_slice(&u16::from(host).to_le_bytes());
    e[4..0x12].copy_from_slice(&tie);
    e[0x12..0x14].copy_from_slice(&names[0].to_le_bytes());
    e[0x14..0x16].copy_from_slice(&names[1].to_le_bytes());
    e[0x16] = nation;
    e[0x17] = goals;
    list[0..2].copy_from_slice(&((count + 1) as i16).to_le_bytes());
    out_of_tournament(records, i16::from(tie[0]), random);
    out_of_tournament(records, i16::from(tie[4]), random);
}

/// A knockout round's ties from `first` closed, one per place in `places`
/// (`FUN_0067f4ba`, `FUN_0067f5bd`, `FUN_0067f6c6`): tie by tie, its winner
/// (`FUN_00422a7c`, +0xd nought the home side) takes its place
/// ([`set_knockout_place`]) and its loser (`FUN_00422ad8`) goes home
/// ([`out_of_tournament`]); then the half as many ties after them note
/// their next match (`FUN_0067f144(first + n, n / 2)`).
fn close_knockout_ties(records: &mut Records, calendar: &Calendar, day: usize, first: usize, places: &[u8], random: &mut crate::random::Random) {
    let name = format!("{DATE_ENTRIES:#x}");
    for (k, &place) in places.iter().enumerate() {
        let at = KNOCKOUT_TIES + (first + k) * KNOCKOUT_TIE;
        let Some(tie) = records.block(&name).and_then(|b| b.get(at..at + KNOCKOUT_TIE)).map(<[u8]>::to_vec) else { continue };
        let (winner, loser) = if tie[0xd] == 0 { (tie[0], tie[4]) } else { (tie[4], tie[0]) };
        set_knockout_place(records, winner, place);
        out_of_tournament(records, i16::from(loser), random);
    }
    note_tie_sides(records, calendar, day, first + places.len(), places.len() / 2);
}

/// A human coach's nation through earns him a hundred of the season's
/// marks (`FUN_00677428` with 200, `FUN_006dd987`).
fn qualified_marks(records: &mut Records, nation: i16) {
    human_marks(records, nation, QUALIFIED_MARKS);
}

/// A nation's human coach earns `marks` of the season's (`FUN_006dd987`
/// on the national side's club object); a nation no human coaches none.
fn human_marks(records: &mut Records, nation: i16, marks: i32) {
    if !human_coached(records, nation) {
        return;
    }
    let coach = usize::from(coach_number(records, nation));
    if let Some(m) = coach.checked_sub(1).and_then(|k| records.managers.get_mut(k)) {
        m.set_season_marks(m.season_marks().wrapping_add(marks));
    }
}

/// A nation out of the tournament (`FUN_006bd1ef` → `FUN_006bd0b2`): each
/// man of its squad is free of both his absences (`FUN_006fe9c9`, the
/// national one — R+0x26c's low half, `national_to` — and the club's —
/// the away kind's low half, `away_to` —, their days nought, which the
/// save keeps as no date at all); then every
/// man made for it ([`crate::newplayer::for_nation`], his picks' bit 1)
/// ends his career into the pool (`FUN_006bbb4a` → `FUN_0066d975`, each
/// drawing as it lands) and leaves the squad (`FUN_0051b819`).
fn out_of_tournament(records: &mut Records, nation: i16, random: &mut crate::random::Random) {
    if team_block(records, nation).is_none() {
        return;
    }
    let mut squad = squad_ids(records, nation);
    for &id in &squad {
        let Some(p) = records.player_mut(id) else { continue };
        p.put::<u8>(NATIONAL_AWAY_KIND, p.get::<u8>(NATIONAL_AWAY_KIND) & 0xf0);
        p.set_national_to([0, 0]);
        p.set_away_kind(p.away_kind() & 0xf0);
        p.set_away_to([0, 0]);
    }
    let made: Vec<u16> = squad.iter().copied().filter(|&id| records.player(id).is_some_and(|p| p.picks() & NO_NATIONAL != 0)).collect();
    for id in made {
        crate::rollover::end_career(records, id, random);
        send_home(&mut squad, id);
    }
    set_squad(records, nation, &squad);
}

/// The tournament's draw (`FUN_0067c6b1`). Each qualifying group's table
/// (`FUN_006b7dac`) gives its winner to the first pot — behind the host
/// of next year's tournament (`DAT_00ae6298[((year + 1) % 100) / 2]`)
/// when that is European (`0x89e0b8`) —, its runner-up to the second and
/// its third-placed to a list sorted by their rates ([`sort_thirds`]).
/// In a world cup's year (`FUN_0067bb89`, the year's remainder by four
/// nought or one) the runners-up take the best third-placed until both
/// pots hold fourteen, the other continents' pots fill by lots
/// ([`world_pot`]), and eight groups take a nation a place, the place
/// first and the group inside it, each from the first pot of the order
/// that gives one; else the third-placed make a pot of their own up to
/// sixteen, and four groups take from the winners till they are out,
/// then the runners-up, then the thirds. A drawn nation coached by a
/// human earns him a hundred of the season's marks; the knockout round
/// stands at the groups (`0xb5dfc0` nought) and the knockout ties and the
/// list at `0xb1ea14` empty. The record of the nations left at home goes
/// to the table at `0xa7c260` (`FUN_006414a9`), which no save keeps.
fn draw_tournament(records: &mut Records, european: &[bool], kinds: &[u8], random: &mut crate::random::Random) {
    use crate::statistics::{GroupLine, NationsGroup};
    let year = i32::from(records.globals.start_year());
    let host = i16::from(records.countries.get::<u8>(HOSTS_AT + usize::try_from((year + 1) % 100 / 2).unwrap_or(0)));
    let nation = |n: i16| usize::try_from(n).ok();
    let mut winners: Vec<i16> = Vec::new();
    if nation(host).and_then(|n| european.get(n)).copied().unwrap_or(false) {
        winners.push(host);
    }
    let mut runners: Vec<i16> = Vec::new();
    let mut thirds: Vec<GroupLine> = Vec::new();
    for g in 0..QUALIFYING_GROUPS {
        let mut table = NationsGroup::of(records, g).map(|group| group.table()).unwrap_or_default();
        table.resize(GROUP_SIZE, GroupLine::default());
        winners.push(table[0].country as i16);
        runners.push(table[1].country as i16);
        thirds.push(table[2]);
    }
    sort_thirds(&mut thirds);
    let mut thirds = thirds.iter().map(|l| l.country as i16);
    let world_cup = matches!(year % 4, 0 | 1);
    let groups = if world_cup { TOURNAMENT_GROUPS } else { TOURNAMENT_GROUPS / 2 };
    let mut drawn = vec![[0i16; TOURNAMENT_GROUP]; groups];
    if world_cup {
        while winners.len() + runners.len() < WORLD_EUROPEANS {
            runners.push(thirds.next().unwrap_or(0));
        }
        let [mut first, mut second, mut third, mut fourth, mut fifth] =
            WORLD_POTS.map(|(kind, count)| world_pot(records, kinds, kind, count, host, random));
        for place in 0..TOURNAMENT_GROUP {
            for group in drawn.iter_mut() {
                // The next pot only where the one before gave none.
                group[place] = [&mut winners, &mut first, &mut runners, &mut second, &mut fourth, &mut third, &mut fifth]
                    .into_iter()
                    .map(|pot| take_from(pot, random))
                    .find(|&n| n != 0)
                    .unwrap_or(0);
            }
        }
    } else {
        let mut third: Vec<i16> = Vec::new();
        while winners.len() + runners.len() + third.len() < CHAMPIONSHIP_NATIONS {
            third.push(thirds.next().unwrap_or(0));
        }
        for place in 0..TOURNAMENT_GROUP {
            for group in drawn.iter_mut() {
                let pot = if !winners.is_empty() {
                    &mut winners
                } else if !runners.is_empty() {
                    &mut runners
                } else {
                    &mut third
                };
                group[place] = take_from(pot, random);
            }
        }
    }
    if let Some(block) = records.block_mut(&format!("{DATE_ENTRIES:#x}")) {
        for (g, nations) in drawn.iter().enumerate() {
            let at = (QUALIFYING_GROUPS + g) * DATE_ENTRY;
            let Some(e) = block.get_mut(at..at + DATE_ENTRY) else { break };
            e.fill(0);
            put16(e, 0, TOURNAMENT_GROUP as i16);
            e[GROUP_RESULTS..GROUP_RESULTS + GROUP_RESULTS_LEN].fill(0xff);
            e[DATE_PAIRS..DATE_PAIRS + TOURNAMENT_SCHEDULE.len()].copy_from_slice(&TOURNAMENT_SCHEDULE);
            for (place, &n) in nations.iter().enumerate() {
                put16(e, DATE_NATIONS + 2 * place, n);
            }
        }
        if let Some(ties) = block.get_mut(KNOCKOUT_TIES..KNOCKOUT_TIES + KNOCKOUT_BYTES) {
            ties.fill(0);
        }
    }
    for &n in drawn.iter().flatten() {
        qualified_marks(records, n);
    }
    records.globals.put::<u16>(KNOCKOUT_ROUND, 0);
    let (at, len) = TOURNAMENT_LIST;
    if let Some(list) = records
        .block_mut(crate::statistics::LISTS)
        .and_then(|b| b.get_mut(at - crate::statistics::LISTS_AT..at - crate::statistics::LISTS_AT + len))
    {
        list.fill(0);
    }
}

/// One nation drawn from a pot (`FUN_0067bfc7`): a place below the pot's
/// count, its nation taken and the pot's last moved into its place; none
/// from an empty pot.
fn take_from(pot: &mut Vec<i16>, random: &mut crate::random::Random) -> i16 {
    if pot.is_empty() {
        return 0;
    }
    pot.swap_remove(random.below(pot.len() as u32) as usize)
}

/// A world cup's pot of one continent (`FUN_0067bdb6`): the host first
/// when he is of its kind, then of the other nations of that kind
/// stronger than two (`DAT_00ae6223`), in their order, as many as the pot
/// still wants at distinct places drawn among them (`FUN_00675698`).
fn world_pot(records: &Records, kinds: &[u8], kind: u8, count: usize, host: i16, random: &mut crate::random::Random) -> Vec<i16> {
    let kind_of = |n: usize| kinds.get(n).copied().unwrap_or(0);
    let mut pot = Vec::new();
    if usize::try_from(host).is_ok_and(|h| kind_of(h) == kind) {
        pot.push(host);
    }
    if count < 1 {
        return pot;
    }
    let candidates: Vec<i16> = (1..NATIONS)
        .filter(|&n| n as i16 != host && records.countries.get::<u8>(NATION_STRENGTH + n) > WORLD_WEAKEST && kind_of(n) == kind)
        .map(|n| n as i16)
        .collect();
    let want = count.saturating_sub(pot.len());
    for k in crate::start_offers::distinct(want, candidates.len() as u32, random) {
        pot.push(candidates.get(k as usize).copied().unwrap_or(0));
    }
    pot
}

/// The third-placed in order (`FUN_0072b9b9` with -1 and `FUN_0072bddb`):
/// a bubble sort that moves a line up past one of fewer points, or past
/// one whose rates stand below its own — the points, the goal difference
/// and the goals per game, each a thousand times, then the games. A line
/// of more points at a lower rate would trade places for ever there; the
/// passes stop here at the most a sort can need.
fn sort_thirds(lines: &mut [crate::statistics::GroupLine]) {
    let rates = |l: &crate::statistics::GroupLine| {
        let games = i32::from(l.games);
        if games < 1 {
            return (0, 0, 0, games);
        }
        let (points, goals, against) = (i32::from(l.points), i32::from(l.goals), i32::from(l.against));
        (points * 1000 / games, (goals - against) * 1000 / games, goals * 1000 / games, games)
    };
    for _ in 0..lines.len() {
        let mut swapped = false;
        for k in 0..lines.len().saturating_sub(1) {
            if lines[k].points < lines[k + 1].points || rates(&lines[k]) < rates(&lines[k + 1]) {
                lines.swap(k, k + 1);
                swapped = true;
            }
        }
        if !swapped {
            break;
        }
    }
}

/// Whether entry `entry` of the international dates names `nation`
/// (`FUN_006b7d18`).
fn entry_holds(records: &Records, entry: usize, nation: i16) -> bool {
    let Some(e) = records.block(&format!("{DATE_ENTRIES:#x}")).and_then(|b| b.get(entry * DATE_ENTRY..entry * DATE_ENTRY + DATE_ENTRY)) else {
        return false;
    };
    let count = usize::try_from(word(e, 0)).unwrap_or(0).min(DATE_NATIONS_MOST);
    (0..count).any(|k| word(e, DATE_NATIONS + 2 * k) == nation)
}

/// A national team's next-match fields in its block (the loaded club's
/// +0xb44 to +0xb4f, a team's +0x250 on): the day, the opponent's land and
/// team (200 a national team), where it is played (0 at home), its kind
/// and its referee.
const NEXT_COUNTRY: usize = 0x252 - 0x20;
const NEXT_NUMBER: usize = 0x254 - 0x20;
const NEXT_VENUE: usize = 0x256 - 0x20;
const NEXT_KIND: usize = 0x258 - 0x20;
const NEXT_REFEREE: usize = 0x25a - 0x20;
/// The kinds `FUN_0062c90e` gives a national team's next match: a
/// qualifier, a friendly, a match of the tournament.
pub const NEXT_QUALIFIER: u8 = 12;
pub const NEXT_FRIENDLY: u8 = 13;
pub const NEXT_TOURNAMENT: u8 = 14;
/// The flags of the international row the finder reads: a tournament's
/// day, a friendly's (its low two bits the slot), a qualifier's (its low
/// six bits the matchday).
const TOURNAMENT_FLAG: u32 = 0x0200_0000;
const FRIENDLY_FLAG: u32 = 0x0400_0000;
const QUALIFIER_FLAG: u32 = 0x0800_0000;
/// The international dates' first six entries are the qualifying groups,
/// the next eight the tournament's (`0x1ba0cfc`), and its knockout ties
/// follow from `0x1ba13cc`, fourteen bytes each, the home side's four
/// bytes first.
const QUALIFYING_GROUPS: usize = 6;
const TOURNAMENT_GROUPS: usize = 8;
const KNOCKOUT_TIES: usize = 0x1ba13cc - 0x1ba07e0;
const KNOCKOUT_TIE: usize = 0xe;
/// The knockout rounds by their day's number (`FUN_0067ee05`'s calls of
/// `FUN_0067ecd4`): the last sixteen, only in a world cup's year, then
/// the quarter-finals, semi-finals and final — the first tie and how many.
const KNOCKOUTS: [(usize, usize); 4] = [(0, 8), (8, 4), (12, 2), (14, 1)];
/// What `FUN_0063b488` leaves in the finder's six bytes for a nation no
/// human coaches: it copies nothing, and the stack the team's loader left
/// behind holds the nation at +0 and -1 at +4 (NewSeason000), so every
/// such team counts its first friendly as booked against itself.
const UNBOOKED_LEFTOVER: [u8; 2] = [0xff, 0xff];

/// A national team's next match as `FUN_0062c90e` writes it: the day, the
/// opponent's four bytes (the second only where the original copies all
/// four), where it is played where the original writes it, and the kind.
struct NationNext {
    day: i16,
    land: u8,
    pad: Option<u8>,
    team: i16,
    venue: Option<i16>,
    kind: u8,
}

/// Whether a human coaches `nation` (`FUN_00677428` with 200: the four
/// humans' national keys from `FUN_006b990d`).
fn human_coached(records: &Records, nation: i16) -> bool {
    (1..=4).any(|id| i16::from(records.globals.get::<u8>(KEY_NATION + id * KEY)) == nation && records.globals.get::<u16>(KEY_TEAM + id * KEY) == 200)
}

/// The national team's next match from the day after `today` to the
/// year's last (`FUN_0062c90e`): on a friendly's day the slot booked —
/// for a nation without a human coach the loader's leftover — on a
/// qualifier's day its pairing in the first of the six groups that names
/// it (the column the matchday's, five on in an odd year), on a
/// tournament's day of an odd year its group's first two pairings or its
/// knockout tie (`FUN_0067ee05`).
fn nation_next(records: &Records, calendar: &Calendar, nation: i16, today: usize) -> Option<NationNext> {
    let year = i32::from(records.globals.start_year() as i16);
    for day in today + 1..crate::calendar::DAYS {
        let code = calendar.entry(INTERNATIONAL_ROW, day);
        let at = |land: i16, venue: i16, kind: u8| NationNext { day: day as i16, land: land as u8, pad: None, team: 200, venue: Some(venue), kind };
        match code & 0x7f00_0000 {
            FRIENDLY_FLAG => {
                let slot = (code & 3) as usize;
                let pick = if coach_number(records, nation) != 0 {
                    friendly_booked(records, nation).get(slot).map_or([0; FRIENDLY_PICK], |p| p.0)
                } else if slot == 0 {
                    [nation as u8, 0, 0, 0, UNBOOKED_LEFTOVER[0], UNBOOKED_LEFTOVER[1]]
                } else {
                    [0; FRIENDLY_PICK]
                };
                if pick[0] != 0 {
                    return Some(NationNext {
                        day: day as i16,
                        land: pick[0],
                        pad: Some(pick[1]),
                        team: i16::from_le_bytes([pick[2], pick[3]]),
                        venue: Some(i16::from_le_bytes([pick[4], pick[5]])),
                        kind: NEXT_FRIENDLY,
                    });
                }
            }
            QUALIFIER_FLAG => {
                let column = (code & 0x3f) as usize + (year % 2) as usize * 5;
                if let Some(group) = (0..QUALIFYING_GROUPS).find(|&g| entry_holds(records, g, nation)) {
                    for (home, away) in (0..3).filter_map(|k| international_pair(records, group, column, k)) {
                        if home == nation {
                            return Some(at(away, 0, NEXT_QUALIFIER));
                        }
                        if away == nation {
                            return Some(at(home, 1, NEXT_QUALIFIER));
                        }
                    }
                }
            }
            TOURNAMENT_FLAG if year % 2 == 1 => {
                let round = (code & 0x3f) as usize;
                if round < 3 {
                    let Some(group) = (QUALIFYING_GROUPS..QUALIFYING_GROUPS + TOURNAMENT_GROUPS).find(|&g| entry_holds(records, g, nation)) else { continue };
                    for (home, away) in (0..2).filter_map(|k| international_pair(records, group, round, k)) {
                        // The group's matches write no ground.
                        let other = if home == nation { away } else if away == nation { home } else { continue };
                        return Some(NationNext { venue: None, ..at(other, 0, NEXT_TOURNAMENT) });
                    }
                } else if let Some(&(first, count)) = KNOCKOUTS.get(round - 3) {
                    // The last sixteen are played only in a world cup's year
                    // (`FUN_0067bb89`).
                    if round == 3 && year % 4 != 1 {
                        continue;
                    }
                    let Some(dates) = records.block(&format!("{DATE_ENTRIES:#x}")) else { continue };
                    let ours = |side: &[u8]| i16::from(side[0]) == nation && u16::from_le_bytes([side[2], side[3]]) == 200;
                    for t in first..first + count {
                        let Some(tie) = dates.get(KNOCKOUT_TIES + t * KNOCKOUT_TIE..KNOCKOUT_TIES + t * KNOCKOUT_TIE + 8) else { break };
                        let (side, venue) = if ours(&tie[0..4]) {
                            (&tie[4..8], 0)
                        } else if ours(&tie[4..8]) {
                            (&tie[0..4], 1)
                        } else {
                            continue;
                        };
                        return Some(NationNext {
                            day: day as i16,
                            land: side[0],
                            pad: Some(side[1]),
                            team: i16::from_le_bytes([side[2], side[3]]),
                            venue: Some(venue),
                            kind: NEXT_TOURNAMENT,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    None
}

/// The entries a friendly record clears at the turn (`FUN_0063b678`):
/// the nine candidates and the three booked, back to back from +0.
const FRIENDLY_ENTRIES: usize = 12;
/// The nations the turn may offer (`FUN_006b9929`'s loop, 1 to 0x73).
const FRIENDLY_NATIONS: std::ops::Range<usize> = 1..0x74;
/// The pools by a nation's strength byte (`DAT_00ae6223`): from 9 the
/// strong (the pool's +0x1da, `FUN_006bded0`), from 6 the middling
/// (+0xf0, `FUN_006bdf10`), from 3 the weak (+6, `FUN_006bdf50`); below 3
/// a nation is never offered.
const STRONG_FROM: u8 = 9;
const MIDDLING_FROM: u8 = 6;
const WEAK_FROM: u8 = 3;
/// The managers whose national keys the turn reads (`FUN_006b990d`: the
/// 32 bytes from `DAT_00b5d17a`, numbers 1 to 4).
const KEYED_MANAGERS: std::ops::RangeInclusive<usize> = 1..=4;

/// The friendlies offered anew at the turn (`FUN_006b9929`, the new
/// season's block of `FUN_006da3a9`, after `FUN_0067c02f`). First the four
/// coaches' records clear (`FUN_0063b678`): every candidate and booked
/// entry's land and team to 0, the scores unplayed. Then every nation from
/// 1 to 0x73 that none of the four humans coaches goes, in its order,
/// into the pool of its strength, and for each human with a nation, slot
/// by slot, three candidates are drawn without putting back
/// (`FUN_006bde10`: one at random, the pool's last taking its place) —
/// the first from the strong, else the middling, else the weak; the
/// second middling, strong, weak; the third weak, middling, strong; 0
/// when all are empty. Each is the land, 200 for its national team and a
/// coin at +4 (`FUN_0078a810(2)`, the three after the three lands); they
/// land in the record of the coach his nation's team names
/// (`FUN_0063b305`), none where it names none — the draws made all the
/// same.
pub fn draw_friendlies(records: &mut Records, random: &mut crate::random::Random) {
    for k in 0..4 {
        if let Some(b) = records.block_mut(&format!("{FRIENDLY_RECORDS:#x}[{k}]")) {
            if b.len() <= FRIENDLY_SCORES + 4 * FRIENDLY_SLOTS {
                continue;
            }
            for e in 0..FRIENDLY_ENTRIES {
                let at = FRIENDLY_CANDIDATES + e * FRIENDLY_PICK;
                b[at] = 0;
                put16(b, at + 2, 0);
            }
            for slot in 0..FRIENDLY_SLOTS {
                b[FRIENDLY_SCORES + 4 * (slot + 1)] = NO_SCORE;
            }
        }
    }
    let coached: Vec<u8> = KEYED_MANAGERS.map(|id| records.globals.get::<u8>(KEY_NATION + id * KEY)).collect();
    // The pools: weak, middling, strong.
    let mut pools: [Vec<u8>; 3] = Default::default();
    for nation in FRIENDLY_NATIONS {
        if coached.contains(&(nation as u8)) {
            continue;
        }
        let strength = records.countries.get::<u8>(crate::season_odds::NATION_STRENGTH + nation);
        let pool = if strength >= STRONG_FROM {
            2
        } else if strength >= MIDDLING_FROM {
            1
        } else if strength >= WEAK_FROM {
            0
        } else {
            continue;
        };
        pools[pool].push(nation as u8);
    }
    let take = |pools: &mut [Vec<u8>; 3], order: [usize; 3], random: &mut crate::random::Random| -> u8 {
        for pool in order {
            let pool = &mut pools[pool];
            if !pool.is_empty() {
                let at = random.below(pool.len() as u32) as usize;
                return pool.swap_remove(at);
            }
        }
        0
    };
    for nation in coached.into_iter().filter(|&n| n != 0) {
        for slot in 0..FRIENDLY_SLOTS {
            let lands = [
                take(&mut pools, [2, 1, 0], random),
                take(&mut pools, [1, 2, 0], random),
                take(&mut pools, [0, 1, 2], random),
            ];
            let mut picks = [FriendlyPick::default(); FRIENDLY_SLOTS];
            for (pick, land) in picks.iter_mut().zip(lands) {
                pick.0 = [land, 0, 200, 0, 0, 0];
            }
            for pick in &mut picks {
                pick.0[4..6].copy_from_slice(&(random.below(2) as u16).to_le_bytes());
            }
            let coach = usize::from(coach_number(records, i16::from(nation)));
            if coach == 0 {
                continue;
            }
            if let Some(b) = records.block_mut(&format!("{FRIENDLY_RECORDS:#x}[{}]", coach - 1)) {
                for (k, pick) in picks.iter().enumerate() {
                    let at = FRIENDLY_CANDIDATES + slot * FRIENDLY_CAND_SLOT + k * FRIENDLY_PICK;
                    if at + FRIENDLY_PICK <= b.len() {
                        b[at..at + FRIENDLY_PICK].copy_from_slice(&pick.0);
                    }
                }
            }
        }
    }
}

/// Every national team's next match noted anew at the new season
/// (`FUN_00630c9f`'s loop over nations 1 to 116, `FUN_0062c90e`): the day,
/// the opponent's land and team, the kind and the referee cleared, then
/// the match found written. A human coach's team has its referee drawn
/// for the match (`FUN_00424407`, not built), and keeps the one it had.
pub fn note_next_matches(records: &mut Records, calendar: &Calendar, today: usize) {
    for nation in 1..NATIONS as i16 {
        note_next_match(records, calendar, nation, today);
    }
}

/// One national team's next match noted anew (`FUN_0062c90e`).
fn note_next_match(records: &mut Records, calendar: &Calendar, nation: i16, today: usize) {
    if !(1..NATIONS as i16).contains(&nation) || team_block(records, nation).is_none() {
        return;
    }
    let next = nation_next(records, calendar, nation, today);
    let human = human_coached(records, nation);
    let Some(b) = records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]")) else { return };
    if b.len() < NEXT_REFEREE + 2 {
        return;
    }
    put16(b, NEXT_DAY, 0);
    b[NEXT_COUNTRY] = 0;
    put16(b, NEXT_NUMBER, 0);
    b[NEXT_KIND] = 0;
    if !(human && next.is_some()) {
        put16(b, NEXT_REFEREE, 0);
    }
    if let Some(m) = next {
        put16(b, NEXT_DAY, m.day);
        b[NEXT_COUNTRY] = m.land;
        if let Some(pad) = m.pad {
            b[NEXT_COUNTRY + 1] = pad;
        }
        put16(b, NEXT_NUMBER, m.team);
        if let Some(venue) = m.venue {
            put16(b, NEXT_VENUE, venue);
        }
        b[NEXT_KIND] = m.kind;
    }
}

/// The successes at the big tournaments (`CInfoNationalteam`'s table,
/// which its `OnInit` copies out with a 0x5418-byte `memcpy`): 117
/// records of 0xb8 bytes at `0xa7c260` — the row count, the year
/// counter at +2 (shown as its +1, stepping by 2 for a country with
/// national teams and by 4 without), ten result ids at +4 and ten
/// coach names of sixteen bytes at +0x18.  Nothing in the exe writes
/// the table, and no save block reaches it — save A's last two blocks
/// end at 0xa7c21c, just short — so it stands zero and the dialog's
/// list stays empty for every land (screen c1-item4-erfolge); the walk
/// is ported for the day the tournaments themselves are simulated.
const RESULTS_AT: u32 = 0xa7c260;
const RESULTS_MOST: usize = 117;
const RESULT_RECORD: usize = 0xb8;
const RESULT_ROWS: usize = 10;
/// The two contests' texts ("Europameisterschaft", "Weltmeisterschaft")
/// and the first of the seven result texts, "nicht qualifiziert" to
/// "Finale gewonnen": the record's ids count up from it (4190..4196).
pub const EUROPEAN_CUP: u16 = 4188;
pub const WORLD_CUP: u16 = 4189;
pub const FIRST_RESULT: u16 = 4190;

/// One tournament a land's team took part in, as the info dialog reads
/// it into a row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Success {
    pub year: i32,
    pub contest: u16,
    pub result: u16,
    pub coach: String,
}

/// `land`'s tournament rows, newest first (`FUN_004cb3b2`): the slots
/// walked down from the counted one.  With national teams behind the
/// land (`DAT_0089e0b8[land]`), a row is a Weltmeisterschaft when the
/// counter leaves 0 or 1 mod 4 (`FUN_004cb372`) and an
/// Europameisterschaft else, and the counter steps by 2; without,
/// every row is a Weltmeisterschaft and it steps by 4.
pub fn successes(records: &Records, land: i16) -> Vec<Success> {
    let (Some(all), Ok(n)) = (records.block(&format!("{RESULTS_AT:#x}")), usize::try_from(land))
    else {
        return Vec::new();
    };
    if n >= RESULTS_MOST {
        return Vec::new();
    }
    all.get(n * RESULT_RECORD..n * RESULT_RECORD + RESULT_RECORD)
        .map_or_else(Vec::new, |r| rows(r, records.countries.has_teams(n)))
}

/// The big flags' names by land (`FUN_0069608b`'s pointer table at
/// `0x8a4890`, 117 of them): the info dialog loads
/// `gross/<name>.bmp` from the flags' archive, and the land it falls
/// back to outside 1..=116 is the 76th, the catch-all "Wel".
pub fn flag_names(exe: &a3_files::exe::Exe) -> std::io::Result<Vec<String>> {
    (0..117u32)
        .map(|n| {
            let at = a3_files::cpr::u32_at(exe.bytes(0x8a4890 + 4 * n, 4)?, 0)?;
            let raw = exe.bytes(at, 40)?;
            let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            Ok(a3_files::sav::cp1252(&raw[..end]))
        })
        .collect()
}

/// The walk of one record, as the dialog's filler runs it.
fn rows(record: &[u8], has_team: bool) -> Vec<Success> {
    let count = usize::try_from(word(record, 0)).unwrap_or(0).min(RESULT_ROWS);
    let mut counter = word(record, 2);
    let mut out = Vec::new();
    for slot in (0..count).rev() {
        let contest = if !has_team || counter.rem_euclid(4) <= 1 { WORLD_CUP } else { EUROPEAN_CUP };
        let result = FIRST_RESULT + u16::try_from(word(record, 4 + slot * 2)).unwrap_or(0);
        let coach = a3_files::sav::cp1252(
            record[0x18 + slot * 0x10..].split(|&b| b == 0).next().unwrap_or_default(),
        );
        out.push(Success { year: i32::from(counter) + 1, contest, result, coach });
        counter -= if has_team { 2 } else { 4 };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;
    use std::path::PathBuf;

    /// The bests lists the original kept in S2c and S2late, a coach of
    /// nation 23: built again from their squads in the week's order —
    /// the kept countries, then the played ones — the same men stand in
    /// all fifteen slots of all ten positions, the last pushed out among
    /// them; their strengths moved with the form of the days since the
    /// week's start, a few tenths, and with them some neighbours' order.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_bests_lists_are_built_as_the_original() {
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let pitch = crate::data::Data::load(&dir).unwrap().rules.pitch;
        for name in ["S2c.an3", "S2late.an3"] {
            let path = dir.parent().unwrap().join("saves-kept").join(name);
            let Ok(save) = Save::read(&path) else { continue };
            let mut records = Records::from_save(save).unwrap();
            let saved: Vec<Vec<Best>> = (1..=10).map(|g| bests(&records, 23, g)).collect();
            assert!(saved[0].iter().any(|e| e.id != 0), "{name} keeps no list");
            let mut built = Bests::new(&records);
            let kept: Vec<u16> = (1..0x75).filter(|&c| records.countries.kind(c) == 2).map(|c| c as u16).collect();
            for country in kept.into_iter().chain(crate::opponent::played_nations(&records)) {
                for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
                    built.offer(&records, &pitch, (country, number));
                }
            }
            if let Some(b) = records.block_mut(&format!("{FRIENDLY_RECORDS:#x}[0]")) {
                b[BESTS..BESTS + BESTS_POSITIONS * BESTS_GROUP].fill(0);
            }
            built.store(&mut records);
            for g in 1..=10 {
                let (built, saved) = (bests(&records, 23, g), &saved[g as usize - 1]);
                let set = |l: &[Best]| {
                    let mut v: Vec<_> = l.iter().map(|e| (e.id, e.country, e.number)).collect();
                    v.sort();
                    v
                };
                assert_eq!(set(&built), set(saved), "{name}, position {g}");
                assert!(built.windows(2).all(|w| w[0].id == 0 || w[1].id == 0 || w[0].strength >= w[1].strength));
                for e in &built {
                    let was = saved.iter().find(|s| s.id == e.id).unwrap();
                    assert!((e.strength - was.strength).abs() <= 4, "{name}, position {g}: {e:?} against {was:?}");
                }
            }
            assert!(bests(&records, 23, 0).is_empty() && bests(&records, 23, 11).is_empty());
        }
    }

    /// The talks' table and the search list over the original's save
    /// (`FUN_006b8f5f`, `FUN_00763518` and `FUN_007635f7`): the flags
    /// read from all twenty entries, counted ones or not; the search
    /// takes a player once under any coach, remembers which coach for
    /// its alert, and the count grows with the entry.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_search_takes_him_once_and_the_talks_read_his_flags() {
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/NewSeason000.an3");
        if !path.exists() {
            eprintln!("no NewSeason000 among the kept saves; the oracle's copy has it");
            return;
        }
        let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
        let country = (1..0x75u16)
            .find(|&c| records.countries.team_count(usize::from(c)) > 0)
            .unwrap();
        let players = records.team(country, 0).unwrap().players();
        let (player, other) = (players[0], players[1]);
        // One entry, at the fifth, over a count left at 0.
        let today = records.globals.day() as i16;
        {
            let b = records.block_mut(&format!("{TALKS_AT:#x}[0]")).unwrap();
            b[TALKS_FIRST..TALKS_FIRST + TALKS_MOST * TALK].fill(0);
            put16(b, TALKS_COUNT, 0);
            let e = TALKS_FIRST + 5 * TALK;
            put16(b, e, player as i16);
            b[e + 2] = 3;
            put16(b, e + 4, today);
        }
        assert_eq!(talk_flags(&records, 0, player), 3, "the scan runs over all twenty");
        assert_eq!(talk_flags(&records, 0, other), 0);
        assert_eq!(talk_flags(&records, 0, 0), 0, "id 0 is asked about in neither direction");
        assert_eq!(talk_count(&records, 0), 0, "the count stands where it was");
        // The search list: one coach's pick, then another's.
        assert!(book_search(&mut records, player, 40, 1));
        assert!(searched(&records, 1, player));
        assert!(!searched(&records, 2, player), "no other coach has picked him");
        assert!(!book_search(&mut records, player, 44, 2), "he stands in the list already");
        assert!(book_search(&mut records, other, 41, 2));
        let b = records.block(&format!("{SEARCH_AT:#x}")).unwrap();
        assert_eq!(word(b, 0), 2);
        assert_eq!((word(b, 2), word(b, 4), word(b, 6)), (player as i16, 40, 1));
        assert_eq!((word(b, 8), word(b, 10), word(b, 12)), (other as i16, 41, 2));
        assert!(searched(&records, 2, other));
    }

    /// The picker's list over the original's save (`FUN_0051b6fe` and
    /// `FUN_0051b819`): a called-up player lands after the last one whose
    /// main position does not beat his — keepers first, not by age — the
    /// list stops at 22, takes neither id 0 nor one already in it, and
    /// sends home every copy of the player it removes; `FUN_0063df96`'s
    /// write-back comes back through `squad_ids` as written, the ids past
    /// the count standing where they were.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_picker_inserts_by_main_position_and_writes_back() {
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/NewSeason000.an3");
        if !path.exists() {
            eprintln!("no NewSeason000 among the kept saves; the oracle's copy has it");
            return;
        }
        let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
        // A first club's players, a second club's to reach past the cap;
        // their main positions, the byte the cache copies at +0x21d.
        let country = (1..0x75u16)
            .filter(|&c| records.countries.kind(usize::from(c)) != 0)
            .find(|&c| {
                records.countries.team_count(usize::from(c)) > 1
                    && records.block(&format!("{NATIONAL_TEAMS:#x}[{c}]")).is_some_and(|b| {
                        b.len() >= NATIONAL_SQUAD + 2 * (SQUAD_MOST + 1)
                    })
            })
            .unwrap();
        let name = format!("{NATIONAL_TEAMS:#x}[{country}]");
        let mut ids = records.team(country, 0).unwrap().players();
        ids.extend(records.team(country, 1).unwrap().players());
        ids.sort();
        ids.dedup();
        let position = |id: u16| records.player(id).map_or(0, |p| p.positions()[0]);
        let keeper = *ids.iter().find(|&&id| position(id) == 1).unwrap();
        let last = *ids.iter().max_by_key(|&&id| position(id)).unwrap();
        let mut squad = Vec::new();
        assert!(call_up(&mut squad, &records, last));
        assert!(call_up(&mut squad, &records, keeper));
        assert_eq!(squad, [keeper, last], "the keeper went in behind the outfielder");
        // The middle one: after the last entry not beating his position.
        let mid = *ids
            .iter()
            .find(|&&id| {
                let p = position(id);
                id != keeper && id != last && p > 1 && p <= position(last)
            })
            .unwrap();
        let before = squad.iter().filter(|&&id| position(id) <= position(mid)).count();
        assert!(call_up(&mut squad, &records, mid));
        assert_eq!(squad.iter().position(|&id| id == mid), Some(before));
        assert!(!call_up(&mut squad, &records, mid), "he stands in it already");
        assert!(!call_up(&mut squad, &records, 0), "id 0 goes nowhere");
        // The cap: 22 named, nothing more, every pair in order.
        for &id in &ids {
            call_up(&mut squad, &records, id);
        }
        assert_eq!(squad.len(), SQUAD_MOST);
        assert!(squad.windows(2).all(|w| position(w[0]) <= position(w[1])));
        assert_eq!(squad.iter().collect::<std::collections::HashSet<_>>().len(), SQUAD_MOST);
        assert!(!call_up(&mut squad, &records, *ids.last().unwrap()));
        // Home, and home again for a player listed twice.
        let gone = squad[0];
        assert!(send_home(&mut squad, gone));
        assert!(!send_home(&mut squad, gone));
        squad.extend([gone, gone]);
        assert!(send_home(&mut squad, gone));
        assert!(!squad.contains(&gone));
        // The write-back and its round trip; the id past the count stands.
        let at = NATIONAL_SQUAD + 2 * squad.len();
        let stale = records.block(&name).unwrap()[at..at + 2].to_vec();
        set_squad(&mut records, country as i16, &squad);
        let team = records.block(&name).unwrap();
        assert_eq!(i16::from_le_bytes([team[NATIONAL_COUNT], team[NATIONAL_COUNT + 1]]), squad.len() as i16);
        assert_eq!(team[at..at + 2].to_vec(), stale);
        assert_eq!(squad_ids(&records, country as i16), squad);
    }

    /// The friendly record of a coach poked into the save
    /// (`FUN_0063b3c2`, `FUN_0063b488`, `FUN_0063b510` and
    /// `FUN_0063b598`): three candidates per slot and what stands
    /// booked read from their offsets; the score only past its 0xff; the
    /// write-back lands where `FUN_0063b510` puts it; a nation without a
    /// coach reads nothing anywhere.  The date entries' pairs come out of
    /// the raw bytes of `0x1ba07c0` as `FUN_006b8149` reads them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_friendly_record_holds_candidates_booked_and_scores() {
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/NewSeason000.an3");
        if !path.exists() {
            eprintln!("no NewSeason000 among the kept saves; the oracle's copy has it");
            return;
        }
        let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
        let nation = (1..0x75i16)
            .find(|&n| team_block(&records, n).is_some())
            .unwrap();
        records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]")).unwrap()[COACH] = 2;
        {
            let b = records.block_mut(&format!("{FRIENDLY_RECORDS:#x}[1]")).unwrap();
            for k in 0..FRIENDLY_SLOTS {
                for p in 0..FRIENDLY_SLOTS {
                    let at = FRIENDLY_CANDIDATES + k * FRIENDLY_CAND_SLOT + p * FRIENDLY_PICK;
                    b[at] = (p + 1) as u8;
                    b[at + 2] = 200;
                }
                let at = FRIENDLY_BOOKED + k * FRIENDLY_PICK;
                b[at..at + FRIENDLY_PICK].fill(0);
            }
            b[FRIENDLY_BOOKED] = 3;
            b[FRIENDLY_BOOKED + 2] = 200;
            b[FRIENDLY_SCORES + 4] = 0xff;
            b[FRIENDLY_SCORES + 8] = 3;
            b[FRIENDLY_SCORES + 9] = 1;
            b[FRIENDLY_SCORES + 12] = 0xff;
        }
        let cands = friendly_candidates(&records, nation);
        assert_eq!(cands[0][2].land(), 3);
        assert_eq!(cands[2][0].team(), 200);
        let booked = friendly_booked(&records, nation);
        assert_eq!((booked[0].land(), booked[0].team()), (3, 200));
        assert_eq!(booked[1], FriendlyPick::default(), "the free slots stand at 0");
        assert_eq!(friendly_score(&records, nation, 0), None, "0xff is no score");
        assert_eq!(friendly_score(&records, nation, 1), Some((3, 1)));
        assert_eq!(friendly_score(&records, nation, 2), None);
        // The write-back of a spun-away pick, which the original still
        // books: the second slot takes the third candidate.
        let mut booked = friendly_booked(&records, nation);
        booked[1] = cands[1][2];
        set_friendly_booked(&mut records, nation, &booked);
        assert_eq!(&records.block(&format!("{FRIENDLY_RECORDS:#x}[1]")).unwrap()[FRIENDLY_BOOKED + FRIENDLY_PICK..FRIENDLY_BOOKED + 2 * FRIENDLY_PICK], &cands[1][2].0);
        assert_eq!(friendly_booked(&records, nation)[1], cands[1][2]);
        // No coach, no record.
        records.block_mut(&format!("{NATIONAL_TEAMS:#x}[{nation}]")).unwrap()[COACH] = 0;
        assert_eq!(friendly_booked(&records, nation), [FriendlyPick::default(); FRIENDLY_SLOTS]);
        assert_eq!(friendly_candidates(&records, nation)[0], [FriendlyPick::default(); FRIENDLY_SLOTS]);
        assert_eq!(friendly_score(&records, nation, 1), None);
        // The date entries: an entry naming a nation, and its pairs by
        // their bytes.
        if let Some(b) = records.block(&format!("{DATE_ENTRIES:#x}")) {
            let entry = (0..DATE_ENTRY_MOST).find(|&idx| {
                let e = &b[idx * DATE_ENTRY..idx * DATE_ENTRY + DATE_ENTRY];
                let count = usize::try_from(word(e, 0)).unwrap_or(0).min(DATE_NATIONS_MOST);
                (0..count).any(|k| word(e, DATE_NATIONS + 2 * k) == nation)
            });
            assert_eq!(date_entry(&records, nation), entry, "the scan finds the same entry");
            if let Some(entry) = entry {
                let e = &b[entry * DATE_ENTRY..entry * DATE_ENTRY + DATE_ENTRY];
                let count = usize::try_from(word(e, 0)).unwrap_or(0).min(DATE_NATIONS_MOST);
                for column in 0..10 {
                    let want: Vec<(i16, i16)> = (0..3)
                        .filter_map(|k| {
                            let at = DATE_PAIRS + column * 6 + k * 2;
                            let (a, c) = (usize::from(e[at]), usize::from(e[at + 1]));
                            (a < count && c < count).then(|| (word(e, DATE_NATIONS + 2 * a), word(e, DATE_NATIONS + 2 * c)))
                        })
                        .collect();
                    assert_eq!(international_pairs(&records, entry, column), want, "column {column}");
                }
            }
        }
    }

    /// The walk of `FUN_004cb3b2` over a crafted record: rows newest
    /// first, the contest by the counter's remainder mod 4 and its step,
    /// the result ids counting up from 4190 and the coaches cut at their
    /// NUL — and, without national teams behind the land, every row a
    /// Weltmeisterschaft with the counter leaping by 4.
    #[test]
    fn the_walk_reads_the_rows_newest_first() {
        let mut record = [0u8; RESULT_RECORD];
        record[0..2].copy_from_slice(&3i16.to_le_bytes());
        record[2..4].copy_from_slice(&2004i16.to_le_bytes());
        for (slot, id) in [(2, 0i16), (1, 5), (0, 6)] {
            record[4 + slot * 2..6 + slot * 2].copy_from_slice(&id.to_le_bytes());
        }
        for (slot, name) in [(2, "Völler"), (1, "Löw"), (0, "Klinsmann")] {
            let at = 0x18 + slot * 0x10;
            let bytes: Vec<u8> = name
                .chars()
                .map(|c| a3_files::bitmap_font::to_cp1252(c).unwrap_or(b'?'))
                .collect();
            record[at..at + bytes.len()].copy_from_slice(&bytes);
        }
        let named = rows(&record, true);
        assert_eq!(
            named,
            [
                Success { year: 2005, contest: WORLD_CUP, result: FIRST_RESULT, coach: "Völler".into() },
                Success { year: 2003, contest: EUROPEAN_CUP, result: FIRST_RESULT + 5, coach: "Löw".into() },
                Success { year: 2001, contest: WORLD_CUP, result: FIRST_RESULT + 6, coach: "Klinsmann".into() },
            ]
        );
        let once = {
            let mut r = [0u8; RESULT_RECORD];
            r[0..2].copy_from_slice(&2i16.to_le_bytes());
            r[2..4].copy_from_slice(&2006i16.to_le_bytes());
            rows(&r, false)
        };
        assert_eq!(
            once,
            [
                Success { year: 2007, contest: WORLD_CUP, result: FIRST_RESULT, coach: String::new() },
                Success { year: 2003, contest: WORLD_CUP, result: FIRST_RESULT, coach: String::new() },
            ]
        );
    }

    /// The friendlies offered at the turn as the original offered them on
    /// NewSeason000 (its human coaching nation 23): the coach's record
    /// holds three slots of three candidates whose lands come out of the
    /// same strength pools, place by place, as the original's — nine
    /// lands, none drawn twice, none coached, none below strength 3 —,
    /// each the national team with a coin at +4; the booked entries and
    /// scores stand cleared, the other records as the original's.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_friendlies_are_offered_out_of_the_original_pools() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/NewSeason000.an3");
        if !path.exists() {
            eprintln!("no NewSeason000 among the kept saves");
            return;
        }
        let load = || Records::from_save(Save::read(&path).unwrap()).unwrap();
        let (mut ours, theirs) = (load(), load());
        for k in 0..4 {
            let b = ours.block_mut(&format!("{FRIENDLY_RECORDS:#x}[{k}]")).unwrap();
            for e in 0..FRIENDLY_ENTRIES {
                b[e * FRIENDLY_PICK] = 0x55;
                put16(b, e * FRIENDLY_PICK + 2, 0x5555);
            }
            for slot in 0..FRIENDLY_SLOTS {
                b[FRIENDLY_SCORES + 4 * (slot + 1)] = 7;
            }
        }
        draw_friendlies(&mut ours, &mut crate::random::Random::new(3));
        let coach = usize::from(coach_number(&theirs, 23));
        assert_ne!(coach, 0, "nation 23 names its coach");
        let strength = |n: u8| theirs.countries.get::<u8>(crate::season_odds::NATION_STRENGTH + usize::from(n));
        let pool = |n: u8| match strength(n) {
            s if s >= STRONG_FROM => 2,
            s if s >= MIDDLING_FROM => 1,
            _ => 0,
        };
        for k in 0..4 {
            let name = format!("{FRIENDLY_RECORDS:#x}[{k}]");
            let (a, b) = (ours.block(&name).unwrap(), theirs.block(&name).unwrap());
            if k + 1 != coach {
                assert_eq!(a[..0x54], b[..0x54], "record {k} as the original's");
                continue;
            }
            let (mut x, mut y) = (Vec::new(), Vec::new());
            for e in 0..9 {
                let (p, q) = (&a[e * FRIENDLY_PICK..(e + 1) * FRIENDLY_PICK], &b[e * FRIENDLY_PICK..(e + 1) * FRIENDLY_PICK]);
                assert_eq!((p[1], word(p, 2)), (0, 200), "candidate {e}");
                assert!(word(p, 4) < 2, "candidate {e}'s coin");
                assert!(p[0] != 23 && strength(p[0]) >= WEAK_FROM, "candidate {e}'s land {}", p[0]);
                assert_eq!(pool(p[0]), pool(q[0]), "candidate {e}: ours {} theirs {}", p[0], q[0]);
                x.push(p[0]);
                y.push(q[0]);
            }
            x.sort_unstable();
            x.dedup();
            assert_eq!(x.len(), 9, "no land drawn twice");
            assert!(!y.contains(&23));
            assert_eq!(a[0x36..0x54], b[0x36..0x54], "booked and scores as the original's");
        }
    }

    /// The original's new season (NewSeason000) noted again from its own
    /// groups and bookings, the fields standing as SeasonEnd364 left them:
    /// every national team's next match comes out as the original's — the
    /// human coach's qualifier, the rest's first friendly against the
    /// loader's leftover — but for the referee the original draws.
    /// The qualifiers drawn at the turn as the original drew them on
    /// NewSeason000 (season 2, 2026, its human coaching nation 23): six
    /// groups of six with their calendar and no result, the human's nation
    /// first in the first group, each pair of places holding the same pot
    /// of the ranking as the original's; the tournament's groups stand. An
    /// odd year keeps its groups.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_qualifiers_draw_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/NewSeason000.an3");
        if !path.exists() {
            eprintln!("no NewSeason000 among the kept saves");
            return;
        }
        let load = || Records::from_save(Save::read(&path).unwrap()).unwrap();
        let (mut ours, theirs) = (load(), load());
        let data = crate::data::Data::load(&dir).unwrap();
        let name = format!("{DATE_ENTRIES:#x}");
        ours.block_mut(&name).unwrap()[..QUALIFYING_GROUPS * DATE_ENTRY].fill(0x55);
        ours.globals.put::<u16>(KNOCKOUT_ROUND, 7);
        draw_qualifiers(&mut ours, &data.rules.pitch.european, &mut crate::random::Random::new(3));
        let (a, b) = (ours.block(&name).unwrap(), theirs.block(&name).unwrap());
        assert_eq!(a[QUALIFYING_GROUPS * DATE_ENTRY..], b[QUALIFYING_GROUPS * DATE_ENTRY..], "the tournament's groups stand");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), 0xffff);
        // Slot k is group k mod 6, place k / 6; each slot's nation comes
        // from the same pot as the original's: the human's, then the
        // ranking's rows below 12, 24 and 37.
        let drawn = |blk: &[u8]| -> Vec<i16> {
            (0..36).map(|k| word(&blk[(k % QUALIFYING_GROUPS) * DATE_ENTRY..], DATE_NATIONS + 2 * (k / QUALIFYING_GROUPS))).collect()
        };
        let pot = |n: i16| {
            if n == 23 {
                return 0;
            }
            let row = (0..0x25).position(|row| theirs.globals.get::<i16>(RANKING_AT + row * RANKING_ROW) == n).expect("ranked");
            1 + POTS.iter().position(|&(from, to)| (from..to).contains(&row)).unwrap()
        };
        for g in 0..QUALIFYING_GROUPS {
            let (x, y) = (&a[g * DATE_ENTRY..(g + 1) * DATE_ENTRY], &b[g * DATE_ENTRY..(g + 1) * DATE_ENTRY]);
            assert_eq!(word(x, 0), 6);
            assert_eq!(x[GROUP_RESULTS..], y[GROUP_RESULTS..], "group {g}'s results and calendar");
        }
        let (mut x, mut y) = (drawn(a), drawn(b));
        assert_eq!(x[0], 23, "the human's nation leads");
        assert_eq!(x.iter().map(|&n| pot(n)).collect::<Vec<_>>(), y.iter().map(|&n| pot(n)).collect::<Vec<_>>());
        x.sort_unstable();
        y.sort_unstable();
        assert_eq!(x, y, "the same 36 nations");
        let mut odd = load();
        odd.globals.set_start_year(2027);
        let before = odd.block(&name).unwrap().to_vec();
        draw_qualifiers(&mut odd, &data.rules.pitch.european, &mut crate::random::Random::new(3));
        assert_eq!(odd.block(&name).unwrap(), &before[..]);
    }

    /// A new game's first qualifiers as the original's (the oracle's new
    /// game, its first-turn dump): from the generator as it stood before
    /// `FUN_0067c02f` there (trace index 775,209), the six groups are drawn
    /// for the coming year's tournament and their first five matchdays
    /// played, every group's block as the original's, in the trace's 216
    /// calls of the draw.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_new_game_draws_and_plays_its_first_qualifiers_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of a new game's first turn among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/new-game/first-turn.an3");
        if !path.exists() {
            eprintln!("no oracle dump of a new game's first turn among the saves");
            return;
        }
        let dump = a3_files::an3::Save::read(&path).unwrap();
        let (mut ours, theirs) = (Records::from_save(dump.clone()).unwrap(), Records::from_save(dump).unwrap());
        assert!(ours.globals.get::<i16>(SEASON_AT) <= 1);
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        let name = format!("{DATE_ENTRIES:#x}");
        ours.block_mut(&name).unwrap()[..QUALIFYING_GROUPS * DATE_ENTRY].fill(0x55);
        ours.globals.put::<u16>(KNOCKOUT_ROUND, 7);
        let start = Random::from_state(114_273_025, 1_000_248_502);
        let mut random = start.clone();
        draw_qualifiers(&mut ours, &data.rules.pitch.european, &mut random);
        let (a, b) = (ours.block(&name).unwrap(), theirs.block(&name).unwrap());
        for g in 0..QUALIFYING_GROUPS {
            let at = g * DATE_ENTRY;
            assert_eq!(a[at..at + DATE_ENTRY], b[at..at + DATE_ENTRY], "qualifying group {g}");
        }
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), theirs.globals.get::<u16>(KNOCKOUT_ROUND));
        let mut count = start.clone();
        let drawn = (0..1000).position(|_| {
            if count == random {
                return true;
            }
            count.below(2);
            false
        });
        // The trace's 216 calls less the three pots' last nations, taken
        // with a range of one, which leaves the generator as it stands.
        assert_eq!(drawn, Some(213));
        assert_eq!(random, Random::from_state(1_176_319_081, 871_609_509));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_nations_next_matches_come_out_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (end, mut b, n) = (load("SeasonEnd364.an3"), load("NewSeason000.an3"), load("NewSeason000.an3"));
        let data = crate::data::Data::load(&dir).unwrap();
        let fields = NEXT_DAY..NEXT_REFEREE + 2;
        for nation in 1..NATIONS as i16 {
            let name = format!("{NATIONAL_TEAMS:#x}[{nation}]");
            let before = end.block(&name).unwrap()[fields.clone()].to_vec();
            b.block_mut(&name).unwrap()[fields.clone()].copy_from_slice(&before);
        }
        note_next_matches(&mut b, &data.calendar, 0);
        let (mut qualifiers, mut friendlies) = (0, 0);
        for nation in 1..NATIONS as i16 {
            let (x, y) = (team_block(&b, nation).unwrap(), team_block(&n, nation).unwrap());
            let upto = if human_coached(&n, nation) { NEXT_REFEREE } else { NEXT_REFEREE + 2 };
            assert_eq!(x[NEXT_DAY..upto], y[NEXT_DAY..upto], "nation {nation}");
            qualifiers += usize::from(y[NEXT_KIND] == NEXT_QUALIFIER);
            friendlies += usize::from(y[NEXT_KIND] == NEXT_FRIENDLY);
        }
        assert!(qualifiers >= 1 && friendlies > 100, "{qualifiers} {friendlies}");
    }
    /// The original's turn from SeasonEnd364 to NewSeason000 made its
    /// human (standing 9, 6009 season points) coach of nation 23 for
    /// 600,000 and 125,000 a round through dialog 356: the offer rule
    /// lists him with the points the season end leaves and lets him go,
    /// and taking 23 on the same day leaves the team, his key, his record
    /// and his career's national stations as the original's.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_taken_national_offer_lands_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("SeasonEnd364.an3").exists() || !keeps.join("NewSeason000.an3").exists() {
            eprintln!("no SeasonEnd364 or NewSeason000 among the saves");
            return;
        }
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let new = load("NewSeason000.an3");
        let prepared = || {
            let mut end = load("SeasonEnd364.an3");
            end.globals.set_date(new.globals.date());
            end.globals.put::<i16>(SEASON_AT, new.globals.get::<i16>(SEASON_AT));
            end.globals.set_start_year(new.globals.start_year());
            end.managers[0].put::<i16>(SEASON_POINTS, new.managers[0].get::<i16>(SEASON_POINTS));
            end
        };
        let mut end = prepared();
        let mut offered = Vec::new();
        for seed in 0..40 {
            let mut r = prepared();
            let offers = draw_offers(&mut r, &mut crate::random::Random::new(seed));
            assert!(offers.iter().all(|(slot, n)| *slot == 0 && !n.is_empty() && n.len() <= OFFERS_MOST));
            offered.extend(offers.into_iter().flat_map(|(_, n)| n));
        }
        assert!(offered.contains(&23), "{offered:?}");
        let ranks: Vec<i16> = (8..25).map(|k| end.globals.get::<i16>(RANKING_AT + k * RANKING_ROW)).collect();
        assert!(offered.iter().all(|n| ranks.contains(n)), "{offered:?}");
        take(&mut end, 0, Terms { nation: 23, salary: 600_000, bonus: 125_000 });
        let (x, y) = (team_block(&end, 23).unwrap(), team_block(&new, 23).unwrap());
        assert_eq!(x[COACH..COACH + 2], y[COACH..COACH + 2]);
        for at in [KEY_NATION + KEY, KEY_TEAM + KEY] {
            assert_eq!(end.globals.get::<u16>(at) & 0xff, new.globals.get::<u16>(at) & 0xff, "{at:#x}");
        }
        let (a, b) = (&end.managers[0], &new.managers[0]);
        assert_eq!(a.national_team(), 23);
        for at in [CONTRACT_SET, CONTRACT_SALARY, CONTRACT_BONUS] {
            assert_eq!(a.get::<i32>(at), b.get::<i32>(at), "{at:#x}");
        }
        let (c, d) = (end.career(0).unwrap(), new.career(0).unwrap());
        assert_eq!(c[0x1c0..0x1c2], d[0x1c0..0x1c2], "national jobs");
        assert_eq!(c[0x1c3], d[0x1c3], "national stations");
        assert_eq!(c[0x624..0x624 + 0x1c * 20], d[0x624..0x624 + 0x1c * 20], "the stations");
    }

    /// The oracle's season the evening before the day-143 qualifiers:
    /// every national block keeps an empty eleven, and the walk's fourth
    /// loop lines each computer's side up by the national rules — eleven
    /// men of its squad who may play for it, though their clubs count
    /// them away —, so a side of the twelfth match (62 against 61) has
    /// men enough on the places 5 to 10 to press.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_qualifiers_day_lines_the_computers_nations_up() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle season dump among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let path = PathBuf::from(oracle).join("runs/season/day-142.an3");
        if !path.exists() {
            eprintln!("no oracle season dump of day 142 among the saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
        let data = crate::data::Data::load(&PathBuf::from(game)).unwrap();
        let row = crate::internationals::qualifiers_row(&records, &data.calendar, 143);
        assert_eq!(row.len(), 18);
        let nations: Vec<i16> = row.iter().flat_map(|m| [m.ids[0] as i16, m.ids[2] as i16]).collect();
        assert!(nations.iter().all(|&n| coach_number(&records, n) == 0 && team(&records, n).unwrap().lineup() == [0; 11]));
        for &n in &nations {
            line_up_computer(&mut records, &data, n);
        }
        let pressing = |records: &Records, n: i16| {
            let t = team(records, n).unwrap();
            let fit = |id: u16| {
                let p = records.player(id).unwrap();
                p.good() & 0x102 != 0
                    && crate::computer_training::cond_percent(p) > 40
                    && crate::computer_training::fresh_percent(p) > 40
            };
            i16::from(t.pressing()) + t.lineup()[5..11].iter().filter(|&&id| fit(id)).count() as i16
        };
        for &n in &nations {
            let t = team(&records, n).unwrap();
            let (eleven, squad) = (t.lineup(), t.players());
            assert!(eleven.iter().all(|id| squad.contains(id)), "nation {n}: {eleven:?}");
            let mut ids = eleven.to_vec();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), 11, "nation {n}");
            let club = loaded_club(&records, &data, n).unwrap();
            for id in eleven {
                let mut status = *club.status.iter().find(|s| s.id == id).unwrap();
                if !crate::opponent::played_nations(&records).contains(&(n as u16)) {
                    status.suspended = national_ban(&records, status.nations[0], id);
                }
                assert!(may_play(&records, &status, n as u8), "nation {n}: man {id}");
            }
        }
        assert_eq!(team(&records, 62).unwrap().pressing(), 1);
        assert!(pressing(&records, 62) > 2 || pressing(&records, 61) > 2);
    }

    /// The world cup drawn behind the qualifiers' last matchday as the
    /// original drew it on day 311 of the oracle's season (its dump of day
    /// 312, 2025): from the generator as it stood before `FUN_0067c6b1`
    /// there (trace index 5,800,691, 947 draws behind the dump's), the
    /// eight groups of four with their calendar and no result, the
    /// knockout ties empty and the round at the groups, in the trace's 56
    /// draws. The day before draws nothing.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_last_qualifiers_day_draws_the_world_cup_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 312 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/season/day-312.an3");
        if !path.exists() {
            eprintln!("no oracle dump of the season's day 312 among the saves");
            return;
        }
        let dump = a3_files::an3::Save::read(&path).unwrap();
        let (mut ours, theirs) = (Records::from_save(dump.clone()).unwrap(), Records::from_save(dump).unwrap());
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        let name = format!("{DATE_ENTRIES:#x}");
        let drawn = QUALIFYING_GROUPS * DATE_ENTRY..KNOCKOUT_TIES + KNOCKOUT_BYTES;
        ours.block_mut(&name).unwrap()[drawn.clone()].fill(0x55);
        ours.globals.put::<u16>(KNOCKOUT_ROUND, 0xffff);
        let start = Random::from_state(927_050_395, 1_504_356_482);
        let mut random = start.clone();
        tournament_day(&mut ours, &data, 310, &mut random);
        assert_eq!(random, start, "no draw on day 310");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), 0xffff);
        tournament_day(&mut ours, &data, 311, &mut random);
        let (a, b) = (ours.block(&name).unwrap(), theirs.block(&name).unwrap());
        for g in 0..TOURNAMENT_GROUPS {
            let at = (QUALIFYING_GROUPS + g) * DATE_ENTRY;
            assert_eq!(a[at..at + DATE_ENTRY], b[at..at + DATE_ENTRY], "the tournament's group {g}");
        }
        assert_eq!(a[drawn.clone()], b[drawn], "the knockout ties");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), 0);
        let mut count = start;
        let draws = (0..1000).position(|_| {
            if count == random {
                return true;
            }
            count.below(2);
            false
        });
        // The trace's 56 draws: the five pots' lots (30) and the places'
        // (26), the last nation of each of the seven pots taken with a
        // range of one, which leaves the generator as it stands.
        assert_eq!(draws, Some(56));
    }

    /// A qualifier's end on save A: the list's ban of one match leaves it
    /// and one of three runs to two; of the nation's men who played, the
    /// second yellow is banned a match, the straight red of kind 10 (ten
    /// in the table) four, the yellow on one national yellow one more;
    /// the yellow on none only counts it, and every one of them a cap.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_qualifiers_end_books_the_nations_bans_and_caps() {
        let game = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (nation, squad) = (1..NATIONS as i16)
            .find_map(|n| team(&records, n).map(|t| t.players()).filter(|s| s.len() >= 6).map(|s| (n as u8, s)))
            .expect("a nation with a squad");
        let list = BAN_LISTS + usize::from(nation) * BAN_LIST;
        let block = records.block_mut(&format!("{DATE_ENTRIES:#x}")).unwrap();
        block[list..list + BAN_ENTRIES * BAN_ENTRY].fill(0);
        block[list..list + 8].copy_from_slice(&[0x34, 0x12, 1, BAN_RED, 0x78, 0x56, 3, BAN_RED]);
        let [second, red, yellow, first, idle] = [squad[0], squad[1], squad[2], squad[3], squad[4]];
        for (id, bits, yellows) in [(second, 0x11, 0), (red, 0x21, 0), (yellow, 0x09, 1), (first, 0x09, 0), (idle, 0x08, 0)] {
            let p = records.player_mut(id).unwrap();
            p.set_match_bits(bits);
            p.set_national_yellows(yellows);
        }
        for &id in &squad[5..] {
            records.player_mut(id).unwrap().set_match_bits(0);
        }
        let caps: Vec<u8> = squad.iter().map(|&id| records.player(id).unwrap().kind_12_matches()).collect();
        book_qualifier(&mut records, nation, QUALIFIER_FLAG, &[(red, 10)]);
        assert_eq!(national_ban(&records, nation, 0x1234), 0);
        assert_eq!(national_ban(&records, nation, 0x5678), 2);
        assert_eq!(
            [second, red, yellow, first, idle].map(|id| national_ban(&records, nation, id)),
            [1, 4, 1, 0, 0]
        );
        let block = records.block(&format!("{DATE_ENTRIES:#x}")).unwrap();
        // the first free entries in the squad's order, each with its kind:
        // the one left behind first, past the one still standing
        let kinds = [3, 7, 11, 15].map(|at| block[list + at]);
        assert_eq!(kinds, [BAN_SECOND_YELLOW, BAN_RED, BAN_RED, BAN_YELLOWS]);
        assert_eq!(
            [yellow, first, idle].map(|id| records.player(id).unwrap().national_yellows()),
            [2, 1, 0]
        );
        for (k, &id) in squad.iter().enumerate() {
            let played = k < 4;
            assert_eq!(records.player(id).unwrap().kind_12_matches(), caps[k].wrapping_add(u8::from(played)), "man {id}");
        }
    }

    /// A qualifier's score on save A: group two's match of its fourth
    /// nation at home to its first (kind 0x08000000 + 2 × 30 + matchday
    /// 7 × 3 + 1) books 3:1 in the cell of row three, column nought; a
    /// nation the group does not hold books in its first place.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_qualifiers_score_lands_in_its_groups_table() {
        let game = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let group = 2 * DATE_ENTRY;
        let nations: Vec<u8> = {
            let b = records.block(&format!("{DATE_ENTRIES:#x}")).unwrap();
            (0..GROUP_SIZE).map(|k| word(b, group + DATE_NATIONS + 2 * k) as u8).collect()
        };
        assert!(nations.iter().all(|&n| n != 0), "group two holds six nations: {nations:?}");
        let stranger = (1..NATIONS as u8).find(|n| !nations.contains(n)).unwrap();
        let cell = |r: &Records, i: usize, j: usize| {
            let at = group + GROUP_RESULTS + i * GROUP_RESULT_ROW + j * 4;
            r.block(&format!("{DATE_ENTRIES:#x}")).unwrap()[at..at + 4].to_vec()
        };
        let before = records.block(&format!("{DATE_ENTRIES:#x}")).unwrap().to_vec();
        book_group_result(&mut records, 0x0800_0000 + 2 * 30 + 7 * 3 + 1, nations[3], nations[0], [3, 1]);
        assert_eq!(cell(&records, 3, 0), [3, 1, 0, 0]);
        let after = records.block(&format!("{DATE_ENTRIES:#x}")).unwrap();
        let changed = (0..before.len()).filter(|&i| before[i] != after[i]).count();
        assert!(changed <= 4, "only the one cell changes, not {changed} bytes");
        book_group_result(&mut records, 0x0800_0000 + 2 * 30, stranger, nations[5], [0, 2]);
        assert_eq!(cell(&records, 0, 5), [0, 2, 0, 0]);
    }

    /// The tournament's squads as the original named them on day 329 of
    /// the oracle's season (2025, its dumps of days 329 and 330): from the
    /// generator as it stood before `FUN_006ba863` there (trace index
    /// 6,126,422), every nation of the eight groups names the men of its
    /// clubs the original named, in its order, and takes as many new men
    /// at each position; the first two nations, the only ones that make
    /// men before a nation the replay's groups do not hold, take the same
    /// ids with the same shirts in the trace's 8,775 draws. Every squad
    /// holds 22 of distinct shirts, and any match to come counts as this
    /// week's.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_tournament_names_its_squads_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 329 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (Ok(before), Ok(after)) = (Save::read(&run.join("day-329.an3")), Save::read(&run.join("day-330.an3"))) else {
            eprintln!("no oracle dumps of the season's days 329 and 330 among the saves");
            return;
        };
        let (mut ours, mut first_two) = (Records::from_save(before.clone()).unwrap(), Records::from_save(before).unwrap());
        let theirs = Records::from_save(after).unwrap();
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        let mut random = Random::from_state(267_690_192, 142_311_044);
        // The draws the first two nations take, counted on a copy.
        let mut count = random.clone();
        let nations: Vec<i16> = {
            let block = ours.block(&format!("{DATE_ENTRIES:#x}")).unwrap();
            (0..TOURNAMENT_GROUPS * TOURNAMENT_GROUP)
                .map(|n| (QUALIFYING_GROUPS + n / 4) * DATE_ENTRY + DATE_NATIONS + 2 * (n % 4))
                .map(|at| i16::from_le_bytes([block[at], block[at + 1]]))
                .collect()
        };
        let men = crate::internationals::club_men(&first_two);
        let tables = (&data.rules.contract, &data.rules.value);
        for &nation in &nations[..2] {
            tournament_squad(&mut first_two, nation, &men, tables, &mut count);
            let squad = squad_ids(&first_two, nation);
            hold_squad(&mut first_two, &squad);
            number_shirts(&mut first_two, &squad, &mut count);
        }
        let mut walked = random.clone();
        let draws = (0..20_000).position(|_| {
            if walked == count {
                return true;
            }
            walked.below(2);
            false
        });
        assert_eq!(draws, Some(8775), "the first two nations' draws");
        tournament_squads(&mut ours, &data, &mut random);
        assert_eq!(ours.globals.get::<i32>(ANY_DAY_AHEAD), 1);
        let made = |records: &Records, id: u16| records.player(id).is_some_and(|p| p.picks() & 2 != 0);
        for (k, &nation) in nations.iter().enumerate() {
            let (a, b) = (squad_ids(&ours, nation), squad_ids(&theirs, nation));
            let real = |records: &Records, squad: &[u16]| -> Vec<u16> { squad.iter().copied().filter(|&id| !made(records, id)).collect() };
            assert_eq!(real(&ours, &a), real(&theirs, &b), "nation {nation}'s men of the clubs");
            let positions = |records: &Records, squad: &[u16]| -> Vec<u8> {
                squad.iter().filter(|&&id| made(records, id)).map(|&id| records.player(id).unwrap().positions()[0]).collect()
            };
            assert_eq!(positions(&ours, &a), positions(&theirs, &b), "nation {nation}'s new men");
            assert_eq!(a.len(), SQUAD_MOST, "nation {nation}");
            let mut shirts: Vec<u8> = a.iter().map(|&id| ours.player(id).unwrap().get::<u8>(NATIONAL_SHIRT)).collect();
            if k < 2 {
                assert_eq!(a, b, "nation {nation}'s squad");
                let theirs_shirts: Vec<u8> = b.iter().map(|&id| theirs.player(id).unwrap().get::<u8>(NATIONAL_SHIRT)).collect();
                assert_eq!(shirts, theirs_shirts, "nation {nation}'s shirts");
            }
            shirts.sort_unstable();
            shirts.dedup();
            assert_eq!(shirts.len(), SQUAD_MOST, "nation {nation}'s shirts apart");
        }
    }

    /// The tournament's first group day (342) of the oracle's season, from
    /// its dump of day 341: the day's list draws the grounds and holds the
    /// eight groups' two pairings each (`FUN_0067dde0`), and the matchday
    /// walks and plays that row (`FUN_00710839`) — the same matches,
    /// grounds and all — and books each score in its group's table after
    /// the qualifiers' six (`FUN_0067e911` → `FUN_006b81fd` on `0x1ba0cfc
    /// + group × 0xda`), the qualifiers' tables untouched.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_tournament_plays_the_group_day_its_list_drew() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 341 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let Ok(save) = Save::read(&std::path::PathBuf::from(oracle).join("runs/season/day-341.an3")) else {
            eprintln!("no oracle dump of the season's day 341 among the saves");
            return;
        };
        let mut records = Records::from_save(save).unwrap();
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        let mut random = Random::from_state(7, 7);
        let mut again = random.clone();
        let (picks, row) = crate::matches::list_day_row(&records, &data.calendar, 342, &mut random);
        assert!(picks.is_empty());
        assert_eq!(row.len(), TOURNAMENT_GROUPS * 2);
        let drawn = crate::internationals::tournament_row(&records, &data.calendar, 342, &mut again);
        let before = records.block(&format!("{DATE_ENTRIES:#x}")).unwrap().to_vec();
        let (played, ..) = crate::matches::walk_day(&mut records, &data, 342, &picks, row, &mut random);
        assert_eq!(
            played.iter().map(|m| (m.ids, m.home_id, m.kind)).collect::<Vec<_>>(),
            drawn.iter().map(|m| (m.ids, m.home_id, m.kind)).collect::<Vec<_>>()
        );
        let after = records.block(&format!("{DATE_ENTRIES:#x}")).unwrap();
        assert_eq!(before[..QUALIFYING_GROUPS * DATE_ENTRY], after[..QUALIFYING_GROUPS * DATE_ENTRY]);
        for m in &played {
            let e = (QUALIFYING_GROUPS + ((m.kind & 0x3f) >> 3) as usize) * DATE_ENTRY;
            let count = usize::try_from(word(after, e)).unwrap();
            let place = |n: u16| (0..count).find(|&k| word(after, e + DATE_NATIONS + 2 * k) == n as i16).unwrap();
            let at = e + GROUP_RESULTS + place(m.ids[0]) * GROUP_RESULT_ROW + place(m.ids[2]) * 4;
            assert_eq!(before[at..at + 4], [0xff; 4], "match {:#x} unplayed before", m.kind);
            assert_eq!(after[at..at + 4], [m.goals[0] as u8, m.goals[1] as u8, 0, 0], "match {:#x}", m.kind);
        }
    }

    /// The oracle's season on the tournament's first group day (342):
    /// nation 65's man 15117 still serves a ban his record holds (R+0x229)
    /// that the nation's list no longer names. Before the group match the
    /// walk's fourth loop leaves the bans standing (`FUN_006ef296` sets
    /// them anew only for a marked match, a qualifier or a friendly), so
    /// the co-trainer's eleven goes without him; before a qualifier the
    /// list frees him and he plays.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_tournament_match_keeps_the_bans_the_men_serve() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle season dump among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let path = PathBuf::from(oracle).join("runs/season/day-342.an3");
        let Ok(save) = Save::read(&path) else {
            eprintln!("no oracle season dump of day 342 among the saves");
            return;
        };
        let mut cup = Records::from_save(save).unwrap();
        let data = crate::data::Data::load(&PathBuf::from(game)).unwrap();
        let (nation, man) = (65, 15117);
        assert_eq!((cup.player(man).unwrap().suspension(), national_ban(&cup, nation as u8, man)), (1, 0));
        line_up_for_match(&mut cup, &data, nation, TOURNAMENT_FLAG, false);
        assert!(!team(&cup, nation).unwrap().lineup().contains(&man));
        assert_eq!(cup.player(man).unwrap().suspension(), 1);
        let mut qualifier = Records::from_save(Save::read(&path).unwrap()).unwrap();
        line_up_computer(&mut qualifier, &data, nation);
        assert!(team(&qualifier, nation).unwrap().lineup().contains(&man));
        assert_eq!(qualifier.player(man).unwrap().suspension(), 0);
    }

    /// The world cup's third group matchday, day 349 of save A's season:
    /// on the day 347 dump with the groups as the day 350 dump holds them,
    /// the groups close as the original's — the last sixteen's ties, the
    /// round at four, and the nations gone home without the men made for
    /// them, every one of whom stood in the original's pool or its
    /// regeneration table by the next day.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_world_cups_last_group_day_closes_its_groups_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 350 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (before, after) = (run.join("day-347.an3"), run.join("day-350.an3"));
        if !before.exists() || !after.exists() {
            eprintln!("no oracle dumps of the season's days 347 and 350 among the saves");
            return;
        }
        let mut ours = Records::from_save(a3_files::an3::Save::read(&before).unwrap()).unwrap();
        let theirs = Records::from_save(a3_files::an3::Save::read(&after).unwrap()).unwrap();
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        let name = format!("{DATE_ENTRIES:#x}");
        let groups = QUALIFYING_GROUPS * DATE_ENTRY..(QUALIFYING_GROUPS + TOURNAMENT_GROUPS) * DATE_ENTRY;
        let played = theirs.block(&name).unwrap()[groups.clone()].to_vec();
        ours.block_mut(&name).unwrap()[groups].copy_from_slice(&played);
        let gone: Vec<i16> = (0..TOURNAMENT_GROUPS)
            .flat_map(|g| crate::statistics::NationsGroup::of(&ours, QUALIFYING_GROUPS + g).unwrap().table()[2..4].to_vec())
            .map(|l| l.country as i16)
            .collect();
        let made: Vec<u16> = gone
            .iter()
            .flat_map(|&n| squad_ids(&ours, n))
            .filter(|&id| ours.player(id).unwrap().picks() & NO_NATIONAL != 0)
            .collect();
        assert!(!made.is_empty());
        let mut random = Random::from_state(927_050_395, 1_504_356_482);
        tournament_day(&mut ours, &data, 349, &mut random);
        let ties = KNOCKOUT_TIES..KNOCKOUT_TIES + 8 * KNOCKOUT_TIE;
        assert_eq!(ours.block(&name).unwrap()[ties.clone()], theirs.block(&name).unwrap()[ties], "the last sixteen");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), theirs.globals.get::<u16>(KNOCKOUT_ROUND));
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), LAST_SIXTEEN_ROUND);
        for &n in &gone {
            assert_eq!(squad_ids(&ours, n), squad_ids(&theirs, n), "nation {n}'s squad");
            for id in squad_ids(&ours, n) {
                let (a, b) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                assert_eq!((a.away_kind() & 0xf, a.get::<u8>(NATIONAL_AWAY_KIND) & 0xf), (0, 0), "man {id}");
                assert_eq!((b.away_kind() & 0xf, b.get::<u8>(NATIONAL_AWAY_KIND) & 0xf), (0, 0), "man {id}");
                assert_eq!((a.away_to(), a.national_to()), (b.away_to(), b.national_to()), "man {id}");
            }
        }
        let pooled = |records: &Records, id: u16| {
            let held = |block: &[u8], from: usize| block[from..].chunks(4).any(|e| e.len() == 4 && u16::from_le_bytes([e[0], e[1]]) == id);
            held(records.block("0xb628d8").unwrap(), 0x3c) || held(records.block("0xb68ea8").unwrap(), 0)
        };
        for &id in &made {
            assert!(pooled(&theirs, id), "the original pooled man {id}");
            assert!(pooled(&ours, id), "man {id} pooled");
        }
    }

    /// On the day 350 dump with the last sixteen's ties as the day 354
    /// dump holds them played, the day 353 end closes that round as the
    /// original's: the quarter-finals' ties, the round at five, and the
    /// losers gone home free of their absences.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_world_cups_last_sixteen_close_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 354 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (before, after) = (run.join("day-350.an3"), run.join("day-354.an3"));
        if !before.exists() || !after.exists() {
            eprintln!("no oracle dumps of the season's days 350 and 354 among the saves");
            return;
        }
        let mut ours = Records::from_save(a3_files::an3::Save::read(&before).unwrap()).unwrap();
        let theirs = Records::from_save(a3_files::an3::Save::read(&after).unwrap()).unwrap();
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        assert_eq!(data.calendar.entry(INTERNATIONAL_ROW, 353), TOURNAMENT_FLAG | WORLD_CUP_LAST_SIXTEEN_END);
        let name = format!("{DATE_ENTRIES:#x}");
        let sixteen = KNOCKOUT_TIES..KNOCKOUT_TIES + 8 * KNOCKOUT_TIE;
        let played = theirs.block(&name).unwrap()[sixteen.clone()].to_vec();
        ours.block_mut(&name).unwrap()[sixteen].copy_from_slice(&played);
        let gone: Vec<i16> = played.chunks(KNOCKOUT_TIE).map(|t| i16::from(if t[0xd] == 0 { t[4] } else { t[0] })).collect();
        tournament_day(&mut ours, &data, 353, &mut Random::from_state(927_050_395, 1_504_356_482));
        let eight = KNOCKOUT_TIES + 8 * KNOCKOUT_TIE..KNOCKOUT_TIES + 12 * KNOCKOUT_TIE;
        assert_eq!(ours.block(&name).unwrap()[eight.clone()], theirs.block(&name).unwrap()[eight], "the quarter-finals");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), theirs.globals.get::<u16>(KNOCKOUT_ROUND));
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), QUARTER_FINAL_ROUND);
        for &n in &gone {
            assert_eq!(squad_ids(&ours, n), squad_ids(&theirs, n), "nation {n}'s squad");
            for id in squad_ids(&ours, n) {
                let (a, b) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                assert_eq!((a.away_to(), a.national_to()), (b.away_to(), b.national_to()), "man {id}");
            }
        }
    }

    /// On the day 354 dump with the quarter-finals as the day 357 dump
    /// holds them played, the day 356 end closes that round as the
    /// original's: the semi-finals' ties, the round at six, and the losers
    /// gone home free of their absences.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_world_cups_quarter_finals_close_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 357 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (before, after) = (run.join("day-354.an3"), run.join("day-357.an3"));
        if !before.exists() || !after.exists() {
            eprintln!("no oracle dumps of the season's days 354 and 357 among the saves");
            return;
        }
        let mut ours = Records::from_save(a3_files::an3::Save::read(&before).unwrap()).unwrap();
        let theirs = Records::from_save(a3_files::an3::Save::read(&after).unwrap()).unwrap();
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        assert_eq!(data.calendar.entry(INTERNATIONAL_ROW, 356), TOURNAMENT_FLAG | WORLD_CUP_QUARTER_FINAL_END);
        let name = format!("{DATE_ENTRIES:#x}");
        let quarters = KNOCKOUT_TIES + 8 * KNOCKOUT_TIE..KNOCKOUT_TIES + 12 * KNOCKOUT_TIE;
        let played = theirs.block(&name).unwrap()[quarters.clone()].to_vec();
        ours.block_mut(&name).unwrap()[quarters].copy_from_slice(&played);
        let gone: Vec<i16> = played.chunks(KNOCKOUT_TIE).map(|t| i16::from(if t[0xd] == 0 { t[4] } else { t[0] })).collect();
        tournament_day(&mut ours, &data, 356, &mut Random::from_state(927_050_395, 1_504_356_482));
        let semis = KNOCKOUT_TIES + 12 * KNOCKOUT_TIE..KNOCKOUT_TIES + 14 * KNOCKOUT_TIE;
        assert_eq!(ours.block(&name).unwrap()[semis.clone()], theirs.block(&name).unwrap()[semis], "the semi-finals");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), theirs.globals.get::<u16>(KNOCKOUT_ROUND));
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), SEMI_FINAL_ROUND);
        for &n in &gone {
            assert_eq!(squad_ids(&ours, n), squad_ids(&theirs, n), "nation {n}'s squad");
            for id in squad_ids(&ours, n) {
                let (a, b) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                assert_eq!((a.away_to(), a.national_to()), (b.away_to(), b.national_to()), "man {id}");
            }
        }
    }

    /// On the day 357 dump with the semi-finals as the day 361 dump holds
    /// them played, the day 360 end closes that round as the original's:
    /// the final's tie, the round at seven, and both losers gone home free
    /// of their absences.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_world_cups_semi_finals_close_as_the_original() {
        use crate::random::Random;
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of the season's day 361 among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (before, after) = (run.join("day-357.an3"), run.join("day-361.an3"));
        if !before.exists() || !after.exists() {
            eprintln!("no oracle dumps of the season's days 357 and 361 among the saves");
            return;
        }
        let mut ours = Records::from_save(a3_files::an3::Save::read(&before).unwrap()).unwrap();
        let theirs = Records::from_save(a3_files::an3::Save::read(&after).unwrap()).unwrap();
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        assert_eq!(data.calendar.entry(INTERNATIONAL_ROW, 360), TOURNAMENT_FLAG | WORLD_CUP_SEMI_FINAL_END);
        let name = format!("{DATE_ENTRIES:#x}");
        let semis = KNOCKOUT_TIES + 12 * KNOCKOUT_TIE..KNOCKOUT_TIES + 14 * KNOCKOUT_TIE;
        let played = theirs.block(&name).unwrap()[semis.clone()].to_vec();
        ours.block_mut(&name).unwrap()[semis].copy_from_slice(&played);
        let gone: Vec<i16> = played.chunks(KNOCKOUT_TIE).map(|t| i16::from(if t[0xd] == 0 { t[4] } else { t[0] })).collect();
        tournament_day(&mut ours, &data, 360, &mut Random::from_state(927_050_395, 1_504_356_482));
        let last = KNOCKOUT_TIES + 14 * KNOCKOUT_TIE..KNOCKOUT_TIES + 15 * KNOCKOUT_TIE;
        assert_eq!(ours.block(&name).unwrap()[last.clone()], theirs.block(&name).unwrap()[last], "the final");
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), theirs.globals.get::<u16>(KNOCKOUT_ROUND));
        assert_eq!(ours.globals.get::<u16>(KNOCKOUT_ROUND), FINAL_ROUND);
        for &n in &gone {
            assert_eq!(squad_ids(&ours, n), squad_ids(&theirs, n), "nation {n}'s squad");
            for id in squad_ids(&ours, n) {
                let (a, b) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                assert_eq!((a.away_to(), a.national_to()), (b.away_to(), b.national_to()), "man {id}");
            }
        }
    }

    /// The season's world cup final on day 363, 1:2 after extra time
    /// between nations 14 and 74 (the dumps of days 361 and 364): the
    /// winner's men count a world cup, the record takes the final with
    /// its top scorer, and both squads lose their made-up men.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_world_cups_final_closes_as_the_original() {
        use crate::random::Random;
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle dump of the season's day 364 among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (before, after) = (run.join("day-361.an3"), run.join("day-364.an3"));
        if !before.exists() || !after.exists() {
            eprintln!("no oracle dumps of the season's days 361 and 364 among the saves");
            return;
        }
        let mut ours = Records::from_save(a3_files::an3::Save::read(&before).unwrap()).unwrap();
        let theirs = Records::from_save(a3_files::an3::Save::read(&after).unwrap()).unwrap();
        let name = format!("{DATE_ENTRIES:#x}");
        let last = KNOCKOUT_TIES + 14 * KNOCKOUT_TIE..KNOCKOUT_TIES + 15 * KNOCKOUT_TIE;
        let played = theirs.block(&name).unwrap()[last.clone()].to_vec();
        ours.block_mut(&name).unwrap()[last].copy_from_slice(&played);
        let squads: Vec<Vec<u16>> = [played[0], played[4]].iter().map(|&n| squad_ids(&ours, i16::from(n))).collect();
        close_final(&mut ours, &mut Random::from_state(7, 7));
        let lists = crate::statistics::LISTS;
        let record = crate::statistics::WORLD_CUPS..crate::statistics::WORLD_CUPS + 2 + 20 * 0x18;
        assert_eq!(ours.block(lists).unwrap()[record.clone()], theirs.block(lists).unwrap()[record], "the world cups' record");
        for (k, &n) in [played[0], played[4]].iter().enumerate() {
            let n = i16::from(n);
            assert_eq!(squad_ids(&ours, n), squad_ids(&theirs, n), "nation {n}'s squad");
            assert!(squad_ids(&ours, n).len() < squads[k].len(), "nation {n}'s made-up men go");
            for id in squad_ids(&ours, n) {
                let (a, b) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                assert_eq!((a.away_to(), a.national_to()), (b.away_to(), b.national_to()), "man {id}");
                assert_eq!(a.titles(), b.titles(), "man {id}'s titles");
            }
        }
    }
}
