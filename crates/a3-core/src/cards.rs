//! Yellow cards: whether one more suspends a player, by the rules of his
//! club's country for its league and its cup, and in the European cups
//! (`FUN_0074612e`, `FUN_007464a4`, `FUN_00746611`); and before the next
//! match, by its kind (`FUN_0062fc1a`; TAKTIK.md in the RE repo).

use crate::records::{Player, Records};

/// The country whose cup counts the league's cards.
const CUP_COUNTS_LEAGUE: u16 = 0x10;

/// The kinds of a club's next match (team +0x258): the league's, the cup's
/// and the European cups'.
pub const LEAGUE_MATCHES: [u8; 2] = [2, 0xb];
pub const CUP_MATCHES: [u8; 2] = [3, 4];
pub const EUROPEAN_MATCHES: std::ops::RangeInclusive<u8> = 5..=10;

/// In the league of a club of `country` and `level`.
pub fn league(records: &Records, country: u16, level: u8, player: &Player) -> bool {
    let [rule, _] = records.countries.card_rules(usize::from(country));
    let cards = player.league_cards()[0];
    match rule {
        0 => cards % 5 == 4,
        1 => cards & 3 == 3,
        2 => cards == 3 || cards >= 6 && cards.is_multiple_of(3),
        3 => cards == 3 || cards == 6 || cards >= 8,
        4 => level < 2 && cards % 5 == 4,
        5 => cards % 7 == 6,
        6 => cards == 4 || cards >= 6 && cards.is_multiple_of(4),
        _ => cards % 5 == 4,
    }
}

/// In the cup of `country`.
pub fn cup(records: &Records, country: u16, player: &Player) -> bool {
    let [_, rule] = records.countries.card_rules(usize::from(country));
    let cards =
        if country == CUP_COUNTS_LEAGUE { player.league_cards()[0] } else { player.cup_cards()[0] };
    match rule {
        1 => cards & 3 == 3,
        2 => cards == 3 || cards >= 6 && cards.is_multiple_of(3),
        3 => cards == 3 || cards == 6 || cards >= 8,
        5 => cards != 0,
        _ => cards % 5 == 4,
    }
}

/// Whether the yellow card just counted (R+0x231 already holding it)
/// suspends a player of a club of `country` from the cup: the cup tie's
/// own reckoning (`FUN_00744de9` → `FUN_00746487` → `FUN_00746339`), each
/// rule of [`cup`] one card later — rule 5 at the second card, not the
/// first.
pub fn cup_booked(records: &Records, country: u16, player: &Player) -> bool {
    let [_, rule] = records.countries.card_rules(usize::from(country));
    let cards =
        if country == CUP_COUNTS_LEAGUE { player.league_cards()[0] } else { player.cup_cards()[0] };
    match rule {
        1 => cards & 3 == 0,
        2 => cards == 4 || cards >= 7 && cards % 3 == 1,
        3 => cards == 4 || cards == 7 || cards >= 9,
        5 => cards > 1,
        _ => cards.is_multiple_of(5),
    }
}

/// In the European cups.
pub fn europe(player: &Player) -> bool {
    let cards = player.europe_cards()[0];
    cards == 2 || cards >= 4 && cards.is_multiple_of(2)
}

/// The kinds of a national team's next match whose warning counts (12 and
/// 14), and the byte of the record whose bit 0 warns (R+0x23a, the club's
/// player object +0x3c by `FUN_00636638`, put to nought in even years).
pub const NATIONAL_MATCHES: [u8; 2] = [0xc, 0xe];
const NATIONAL_WARNING: usize = 0x23a;

/// Whether one more yellow card in the national team's next match, of
/// `kind`, suspends a player: a national club's case of `FUN_0062fc1a`
/// (club +0x103 = 200).
pub fn national(kind: u8, player: &Player) -> bool {
    NATIONAL_MATCHES.contains(&kind) && player.get::<u8>(NATIONAL_WARNING) & 1 == 1
}

/// Whether one more yellow card in the next match, of `kind`, suspends a
/// player of a club of `country` and `level`: the line-up's warning, and
/// whom the tactics offer to collect one. In the European cups the game asks
/// for more than one card so far, not its own rule.
pub fn before_match(records: &Records, country: u16, level: u8, kind: u8, player: &Player) -> bool {
    if EUROPEAN_MATCHES.contains(&kind) {
        player.europe_cards()[0] > 1
    } else if LEAGUE_MATCHES.contains(&kind) {
        league(records, country, level, player)
    } else if CUP_MATCHES.contains(&kind) {
        cup(records, country, player)
    } else {
        false
    }
}

/// A man's suspension for his club's next match, of `kind` (`FUN_0062f66d`
/// with the club object's next kind +0xb4c, into his object's +0x30 that
/// goes back to R+0x229): a national match's (12 to 15) his nation's list
/// keeps (`FUN_006b871a`, [`crate::national::national_ban`]); a man whose
/// contract has run out (no year left, his object's +0x94) and the low
/// bits of R+0x271 clear stands at 0x40; else a ban of weeks in force
/// (R+0x22a) is the mark, and without one the match's kind picks it: a
/// European cup's (5 to 10) the European ban (R+0x238), one for a man
/// whose terms bar him from those cups (0x10); the cup's and the
/// supercup's (3, 4) the league's ban where it is a straight red's (bit
/// 7 of its second byte), else one where a cup ban stands; the league's
/// and the relegation's (2, 0xb) the league ban's games; kind 1 those of
/// a straight red's league ban; any other none.
pub fn next_match_mark(records: &Records, kind: u8, p: &Player) -> u8 {
    if (12..=15).contains(&kind) {
        return crate::national::national_ban(records, p.nation(), p.id());
    }
    if crate::free_agents::years_left(records, p) == 0 && p.picks() & 0xf == 0 {
        return RUN_OUT;
    }
    if p.banned_weeks() != 0 {
        return p.banned_weeks();
    }
    let [games, bits] = league_ban_loaded(records, p);
    match kind {
        5..=10 if p.terms() & NOT_IN_EUROPE != 0 => 1,
        5..=10 => p.europe_ban(),
        3 | 4 if bits & STRAIGHT_RED == 0 => u8::from(p.cup_ban() != 0),
        3 | 4 | 2 | 0xb => games,
        1 if games != 0 && bits & STRAIGHT_RED != 0 => games,
        _ => 0,
    }
}

/// A club's men marked for its next match of `kind` (`FUN_0062f609`, each
/// man of the squad by `FUN_0062f66d`): every man's suspension (R+0x229)
/// set anew by [`next_match_mark`].
pub fn mark_squad(records: &mut Records, (country, number): (u16, u16), kind: u8) {
    let Some(team) = records.team(country, number) else { return };
    for id in team.players() {
        let Some(mark) = records.player(id).map(|p| next_match_mark(records, kind, p)) else { continue };
        if let Some(p) = records.player_mut(id) {
            p.set_suspension(mark);
        }
    }
}

/// The mark of a man without a contract, a contract term barring him
/// from the European cups, and the league ban's straight red.
const RUN_OUT: u8 = 0x40;
const NOT_IN_EUROPE: u16 = 0x10;
const STRAIGHT_RED: u8 = 0x80;

/// The league ban (R+0x22f, R+0x230) as the club object loads it
/// (`FUN_00636638`, its +0x35/+0x36): a straight red's (bit 7 of the
/// second byte) only while the day of the sending-off (R+0x1f2) is set
/// and not yet past (`DAT_00b5cbd4`), any other as it stands.
/// The league ban and the sending-off's day (R+0x1f2, the object's
/// +0xc6) as the club object loads them and its write-back keeps them
/// (`FUN_00636638`, `FUN_00637177`): the ban as [`league_ban_loaded`]
/// leaves it, the day cleared once past or where no ban's games stand.
pub(crate) fn league_ban_on_load(records: &Records, p: &Player) -> ([u8; 2], i16) {
    let ban = league_ban_loaded(records, p);
    let on = p.sent_off_on();
    let on = if on == 0 || on < records.globals.day() as i16 || ban[0] == 0 { 0 } else { on };
    (ban, on)
}

fn league_ban_loaded(records: &Records, p: &Player) -> [u8; 2] {
    let ban = p.league_ban();
    let on = p.sent_off_on();
    if (on == 0 || on < records.globals.day() as i16) && ban[1] & STRAIGHT_RED != 0 { [0, 0] } else { ban }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On save A: country 28's cup takes rule 5 — the man on one yellow
    /// is warned before the tie, but the tie's own reckoning bans him only
    /// at the second (`FUN_00746339`); a rule-1 cup's at the fourth.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_cup_tie_bans_a_yellow_one_card_after_the_warning() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept").join("A.an3");
        if !path.exists() {
            eprintln!("no A.an3 among the kept saves");
            return;
        }
        let r = Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap();
        assert_eq!(r.countries.card_rules(28)[1], 5);
        assert_eq!(r.countries.card_rules(14)[1], 1);
        let mut p = r.player(6562).unwrap().clone();
        let with = |p: &mut Player, n: u8| p.set_cup_cards([n, 0, 0]);
        with(&mut p, 1);
        assert!(cup(&r, 28, &p));
        assert!(!cup_booked(&r, 28, &p));
        with(&mut p, 2);
        assert!(cup_booked(&r, 28, &p));
        with(&mut p, 3);
        assert!(cup(&r, 14, &p) && !cup_booked(&r, 14, &p));
        with(&mut p, 4);
        assert!(cup_booked(&r, 14, &p));
    }
}
