//! The human manager's own honours (`FUN_006b5497` and `FUN_006b583a`,
//! behind [`crate::honours::honour`]'s human branch): a club with a human
//! manager (club +0x8b, the team's second [`crate::records::Team::humans`]
//! byte) credits
//! no person at all but his own career record, the block
//! `0xa4de58[<slot>]` the personal page at dialog 405 shows
//! (ERFOLGE.md §A.1). A kind the game marks ([`crate::honours::marked`],
//! `DAT_008a56b8`) goes into the record's window of the last fifty
//! titles — the kind, the season (the game's own count,
//! [`crate::records::Globals::seasons`], 1 at the start), the club's
//! country and its
//! number there — the oldest of the fifty giving way as the fiftieth
//! comes in, and one more on the mark of the manager's current station:
//! championships at +0x18, the European cups at +0x19, the cups at +0x1a
//! and every other marked kind at +0x1b. A national team's title — kinds
//! 0xb and 0xc, of the international tournaments the replica plays no
//! final of — marks his last national team's station instead, the world's
//! title at +0x1a and the European one at +0x18. Every kind counts in its
//! own counter at the head of the record: the championship at +0, the cup
//! at +2, the cup's finalist at +4, a promotion at +0x16, and so on to
//! the international tournaments' at +0x1c to +0x20. A championship
//! lifts the manager's own count of titles as well (his record's +0x210,
//! the manager object's +0xdc), which the highscore lists add up.
//!
//! What the same two functions touch on the manager *object* and what
//! never reaches the save with it is not kept: the level's marks behind
//! `FUN_006a6805`, `FUN_006a6821`, `FUN_006a683d` and `FUN_006a6859`,
//! the object's own count at +0x17c6, and the club's season object
//! (`FUN_0061436f`, see [`crate::honours`]).

use crate::records::Records;

/// A human manager's matches of the season (record +0x182, the object's
/// +0x96) and his station's two running figures, games and wins (+0x214,
/// +0x216, the object's +0xe0 and +0xe2); then by the match's family the
/// games and wins of the league (+0x21c, +0x220, dwords), the cup
/// (+0x224, +0x226), the European cups (+0x228, +0x22a) and his national
/// team (+0x22c, +0x22e).
const SEASON_MATCHES: usize = 0x182;
const STATION_GAMES: usize = 0x214;
const STATION_WINS: usize = 0x216;
const LEAGUE_GAMES: usize = 0x21c;
const LEAGUE_WINS: usize = 0x220;
const CUP_GAMES: usize = 0x224;
const EUROPE_GAMES: usize = 0x228;
const NATIONAL_GAMES: usize = 0x22c;
const FAMILY: u32 = 0x7f00_0000;
const CUP: u32 = 0x4000_0000;
const EUROPE: u32 = 0x5000_0000;
const NATIONAL_TEAM: u16 = 200;

/// A competitive match booked on the human manager of one of its sides
/// (`FUN_006f0efd` after each match's books, home side then away): a
/// human club (`FUN_00677428`) with a manager (club +0x8b) counts it, a
/// win when it scored more; `family` is the match record's +0x20.
pub(crate) fn book_match(records: &mut Records, (country, number): (u8, u16), family: u32, won: bool) {
    let human = if number == NATIONAL_TEAM {
        false
    } else {
        crate::statistics::human_clubs(records).contains(&(country, number as i16))
    };
    let Some(manager) = records.team(u16::from(country), number).filter(|_| human).map(|t| t.humans()[1]) else { return };
    let Some(m) = usize::from(manager).checked_sub(1).and_then(|s| records.managers.get_mut(s)) else { return };
    let won = i16::from(won);
    for (at, by) in [(SEASON_MATCHES, 1), (STATION_GAMES, 1), (STATION_WINS, won)] {
        m.put::<i16>(at, m.get::<i16>(at).wrapping_add(by));
    }
    match family & FAMILY {
        0 => {
            m.put::<i32>(LEAGUE_GAMES, m.get::<i32>(LEAGUE_GAMES).wrapping_add(1));
            m.put::<i32>(LEAGUE_WINS, m.get::<i32>(LEAGUE_WINS).wrapping_add(i32::from(won)));
        }
        f => {
            let at = match f {
                EUROPE => EUROPE_GAMES,
                CUP => CUP_GAMES,
                _ if number == NATIONAL_TEAM => NATIONAL_GAMES,
                _ => return,
            };
            m.put::<i16>(at, m.get::<i16>(at).wrapping_add(1));
            m.put::<i16>(at + 2, m.get::<i16>(at + 2).wrapping_add(won));
        }
    }
}

/// The window's count (`+0x26`) and the count of all marked titles
/// (`+0x28`), both fifteen at the window's fiftieth entry.
const WINDOW_COUNT: usize = 0x26;
const TOTAL: usize = 0x28;
/// The window's entries, eight bytes each — the kind, the season, the
/// country and the number. The first of them stands where the count of
/// them is one, which is why the original writes at `+0x22 + count * 8`.
const ENTRIES: usize = 0x2a;
const ENTRY: usize = 8;
const WINDOW: usize = 50;
/// The stations: their counts, where their rows stand, and what a title
/// adds to the last row's mark.
const CLUB_STATIONS: usize = 0x1c2;
const NATIONAL_STATIONS: usize = 0x1c3;
const CLUBS_AT: usize = 0x1c4;
const NATIONALS_AT: usize = 0x624;
const STATION: usize = 0x1c;
const WON_CHAMPIONSHIPS: usize = 0x18;
const WON_EUROPEAN: usize = 0x19;
const WON_CUPS: usize = 0x1a;
const WON_OTHER: usize = 0x1b;
/// A national team's station: the European title at +0x18, the world's at
/// +0x1a.
const WON_CONTINENTAL: usize = 0x18;
const WON_WORLD: usize = 0x1a;

/// Where a kind of title counts in the career record (`FUN_006b583a`).
fn counter(kind: u8) -> Option<usize> {
    match kind {
        1 => Some(0x0),
        2 => Some(0x16),
        3 => Some(0x18),
        4 => Some(0x2),
        5 => Some(0x6),
        6 => Some(0x8),
        7 | 8 => Some(0xc),
        9 => Some(0x12),
        10 => Some(0x14),
        0xb => Some(0x1e),
        0xc => Some(0x1a),
        0xd => Some(0x4),
        0xe => Some(0xa),
        0xf => Some(0xe),
        0x10 => Some(0x1c),
        0x11 => Some(0x20),
        _ => None,
    }
}

/// The title of `kind` won by the club of `country` and `number` in the
/// career of the human in slot `slot` ([`fun@FUN_006b5497`] writing the
/// record, [`fun@FUN_006b583a`] its counters): a marked kind into the
/// window of titles and onto the current station's mark, and every kind
/// once more in the kind's own counter. A championship counts in the
/// manager record as well.
pub fn title(records: &mut Records, slot: usize, country: u16, number: u16, kind: u8) {
    let season = records.globals.seasons();
    let club = records.team(country, number).map(|t| (t.country(), t.number()));
    let (country, number) = club.unwrap_or((0, 0));
    if let Some(car) = records.career_mut(slot) {
        if crate::honours::marked(kind) {
            bump(car, TOTAL);
            let mut count = word(car, WINDOW_COUNT).wrapping_add(1);
            if count == i16::try_from(WINDOW).unwrap() {
                // The window gives up its oldest entry.
                car.copy_within(ENTRIES + ENTRY..ENTRIES + ENTRY + (WINDOW - 1) * ENTRY, ENTRIES);
                count -= 1;
            }
            store(car, WINDOW_COUNT, count);
            if let Ok(n) = usize::try_from(count) {
                if let Some(e) = car.get_mut(ENTRIES + (n - 1) * ENTRY..ENTRIES + n * ENTRY) {
                    e[0] = kind;
                    e[2..4].copy_from_slice(&season.to_le_bytes());
                    e[4] = country;
                    e[6..8].copy_from_slice(&u16::from(number).to_le_bytes());
                }
            }
            mark_station(car, kind);
        }
    }
    // `FUN_006b5497`'s last: the played country's all-time list takes his
    // row by the counters as they stood (`FUN_006b583a` counts after).
    if records.globals.played(i16::from(country))
        && let Some(row) = crate::honours::manager_row(records, slot)
    {
        crate::honours::enter_all_time(records, u16::from(country), &row);
    }
    if let Some(car) = records.career_mut(slot) {
        if let Some(at) = counter(kind) {
            bump(car, at);
        }
    }
    if kind == crate::honours::CHAMPIONSHIP
        && let Some(m) = records.managers.get_mut(slot)
    {
        let mut titles = m.titles();
        titles[0] = titles[0].wrapping_add(1);
        m.set_titles(titles);
    }
}

/// The most national stations a career keeps (`FUN_006fdb68`'s 0x14);
/// the count of national jobs at +0x1c0.
const NATIONAL_STATIONS_MOST: usize = 0x14;
const NATIONAL_JOBS: usize = 0x1c0;

/// The human in `slot` becomes coach of `nation` (`FUN_006fdb68`): with
/// the window full its oldest station goes; the free entry is cleared.
/// Where his last station is that nation's and closed this year it opens
/// again (its end date nought); else a new one starts today, the team
/// 200 and the mark 3, and his national jobs count one more.
pub fn joined_national_team(records: &mut Records, slot: usize, nation: u8) {
    let [day, month, year] = records.globals.date();
    let Some(car) = records.career_mut(slot) else { return };
    if usize::from(car[NATIONAL_STATIONS]) == NATIONAL_STATIONS_MOST {
        car.copy_within(NATIONALS_AT + STATION..NATIONALS_AT + NATIONAL_STATIONS_MOST * STATION, NATIONALS_AT);
        car[NATIONAL_STATIONS] -= 1;
    }
    let count = usize::from(car[NATIONAL_STATIONS]);
    car[NATIONALS_AT + count * STATION..][..STATION].fill(0);
    if let Some(last) = count.checked_sub(1) {
        let row = &mut car[NATIONALS_AT + last * STATION..][..STATION];
        if row[0] == nation && u16::from_le_bytes([row[0xa], row[0xb]]) == year as u16 {
            row[8..0xc].fill(0);
            return;
        }
    }
    let row = &mut car[NATIONALS_AT + count * STATION..][..STATION];
    row[0] = nation;
    row[2..4].copy_from_slice(&200u16.to_le_bytes());
    row[4] = day as u8;
    row[5] = month as u8;
    row[6..8].copy_from_slice(&(year as u16).to_le_bytes());
    row[0xd] = 3;
    car[NATIONAL_STATIONS] += 1;
    let jobs = u16::from_le_bytes([car[NATIONAL_JOBS], car[NATIONAL_JOBS + 1]]).wrapping_add(1);
    car[NATIONAL_JOBS..NATIONAL_JOBS + 2].copy_from_slice(&jobs.to_le_bytes());
}

/// The human in `slot` leaves his national team for `reason`
/// (`FUN_006fdf90`): his last national station gets today's date and the
/// reason, its three figures nought. Without a station nothing happens.
pub fn left_national_team(records: &mut Records, slot: usize, reason: u8) {
    let [day, month, year] = records.globals.date();
    let Some(car) = records.career_mut(slot) else { return };
    let Some(last) = usize::from(car[NATIONAL_STATIONS]).checked_sub(1) else { return };
    let row = &mut car[NATIONALS_AT + last * STATION..][..STATION];
    row[8] = day as u8;
    row[9] = month as u8;
    row[0xa..0xc].copy_from_slice(&year.to_le_bytes());
    row[0xc] = reason;
    row[0xe..0x12].fill(0);
    row[0x14..0x18].fill(0);
}

/// The career's counts of endings: by dismissal (reasons 0 and 3, the
/// personal page's "Entlassen") and by stepping down (reason 4, "Selbst
/// gegangen").
const DISMISSED: usize = 0x1ba;
const STEPPED_DOWN: usize = 0x1bc;

/// The human in `slot` leaves his club for `reason` (`FUN_006fddfe`, from
/// `FUN_006da0fe` at a career's end with reason 4). First the season's
/// youth and service marks go into his honour marks (`FUN_006dd39a`:
/// object +0xc8 and +0xcc into +0xd4). Then his last club station gets
/// today's date, the reason, the manager's two running figures (object
/// +0xe0, +0xe2) and the sum of his nine marks (`FUN_006dd9f1`); a
/// dismissal (0 or 3) or a step down (4) counts at the record's head.
/// Without a station the record stays as it is.
pub fn left_club(records: &mut Records, slot: usize, reason: u8) {
    let Some(m) = records.managers.get_mut(slot) else { return };
    m.set_honour_marks(m.honour_marks().wrapping_add(m.youth_marks()).wrapping_add(m.service_marks()));
    m.set_youth_marks(0);
    m.set_service_marks(0);
    let figures = m.station_figures();
    let marks: i32 = {
        let m = &records.managers[slot];
        crate::evaluation::marks(records, m, slot + 1).iter().fold(0i32, |a, &b| a.wrapping_add(b))
    };
    let [day, month, year] = records.globals.date();
    let Some(car) = records.career_mut(slot) else { return };
    let Some(last) = usize::from(car[CLUB_STATIONS]).checked_sub(1) else { return };
    let Some(row) = car.get_mut(CLUBS_AT + last * STATION..CLUBS_AT + (last + 1) * STATION) else { return };
    row[8] = day as u8;
    row[9] = month as u8;
    row[0xa..0xc].copy_from_slice(&year.to_le_bytes());
    row[0xc] = reason;
    row[0xe..0x10].copy_from_slice(&figures[0].to_le_bytes());
    row[0x10..0x12].copy_from_slice(&figures[1].to_le_bytes());
    row[0x14..0x18].copy_from_slice(&marks.to_le_bytes());
    match reason {
        0 | 3 => bump(car, DISMISSED),
        4 => bump(car, STEPPED_DOWN),
        _ => {}
    }
}

/// Whether a club stands in its league's relegation places
/// (`FUN_00677d72`): a club of a followed country (not the list's end,
/// `;`) in one of its leagues, placed below the league's size less its
/// relegations (the league's G+0 and G+0x20).
pub(crate) fn going_down(records: &Records, club: (u8, u16)) -> bool {
    const NO_COUNTRY: u8 = b';';
    let Some(team) = records.team(club.0.into(), club.1) else { return false };
    let (country, level) = (team.country(), team.level());
    if !records.globals.played(country.into()) || country == NO_COUNTRY {
        return false;
    }
    if i16::from(level) >= records.countries.leagues(country.into()) {
        return false;
    }
    let Some(league) = crate::opponent::League::of(records, country.into(), level) else { return false };
    (league.teams() as i16).wrapping_sub(league.relegations()) < i16::from(team.table_place())
}

/// What leaving `club` costs the human in `slot` (`FUN_006d9f70`, from
/// `FUN_006da0fe` after his last station is closed): 40 of his standing
/// marks (the manager object's +0xd8, `FUN_006dd8f3`) when the club stands
/// in the relegation places, else 10, and 8 of his nerves (`FUN_006be82b`,
/// clamped to 0..100 by `FUN_006be903`), then his playing self leaves the
/// squad ([`player_manager_leaves`]).
pub fn leaving_costs(records: &mut Records, slot: usize, club: (u8, u16)) {
    let by = if going_down(records, club) { 40 } else { 10 };
    let Some(m) = records.managers.get_mut(slot) else { return };
    m.set_standing_marks(m.standing_marks().wrapping_sub(by));
    m.set_nerves((m.nerves() - 8).clamp(0, 100));
    player_manager_leaves(records, slot, club);
}

/// The human's own player record: 17000 past his number, his slot's
/// (`FUN_006363d7` on the manager object's +0x1a, which `FUN_006a426b`
/// fills with the slot it is built for, not from the record).
const PLAYER_MANAGERS: u16 = 17_000;

/// The human in `slot` leaving `club` takes his playing self out of its
/// squad (`FUN_0070ddbf`, the end of `FUN_006d9f70` and of the
/// dismissal's `FUN_005dff2f`): when player 17000 + his number stands in
/// it (`FUN_00677f9f`), he leaves the squad, the line-up and the bench
/// (`FUN_0070e01a`, `FUN_0070d9c5`), his club's bytes kept, and he plays
/// no more (the object's +0x26, the record's +0x2e8). The computer's week
/// then trains the club without him (`FUN_0074c3f5` walks the squad).
pub(crate) fn player_manager_leaves(records: &mut Records, slot: usize, club: (u8, u16)) {
    if slot >= records.managers.len() {
        return;
    }
    let id = PLAYER_MANAGERS + slot as u16 + 1;
    let Some(team) = records.team_mut(u16::from(club.0), club.1) else { return };
    let squad = team.players();
    if !squad.contains(&id) {
        return;
    }
    let squad: Vec<u16> = squad.into_iter().filter(|&q| q != id).collect();
    team.set_players(&squad);
    let clear = |slots: &mut [u16]| slots.iter_mut().filter(|s| **s == id).for_each(|s| *s = 0);
    let mut lineup = team.lineup();
    clear(&mut lineup);
    team.set_lineup(lineup);
    let mut bench = team.bench();
    clear(&mut bench);
    team.set_bench(bench);
    records.managers[slot].set_playing(0);
}

/// The human managers' nerves after the walk (`FUN_006bdf80`, which
/// `FUN_00710839` runs between the walk `FUN_006f38b0` and the matchday's
/// end `FUN_007108d3`): each side of the row standing in the humans'
/// lists (+0x474 bits 1 and 2, `FUN_00677428`) whose club a human
/// manages (club +0x8a) moves his nerves (the manager object's +0x32),
/// the home side's by `FUN_006be123`, the away side's by its mirror
/// `FUN_006be451` ([`match_nerves`]).
pub(crate) fn nerves_after_walk(records: &mut Records, row: &[crate::sim::Match], random: &mut crate::random::Random) {
    for m in row {
        for which in 0..2 {
            if m.nat_bits & (1 << which) == 0 {
                continue;
            }
            let Some(slot) = records.team(m.ids[which * 2], m.ids[which * 2 + 1]).and_then(|t| usize::from(t.human()).checked_sub(1)) else {
                continue;
            };
            if slot < records.managers.len() {
                match_nerves(records, slot, m, which, random);
            }
        }
    }
}

/// The match kind (+0x20 & 0x7f000000) of the national cup, and its
/// final's tie index (+0x20 & 0x3f) — the one late branch of
/// [`match_nerves`]' that can hold; the others (`0x400`, `0x100`,
/// `0x200` against the kind's top bits) never do.
const NATIONAL_CUP: u32 = 0x4000_0000;
const NATIONAL_CUP_FINAL: u32 = 0x3e;

/// One human's nerves after his side's match (`FUN_006be123` for the home
/// side, `FUN_006be451` for the away side): a point down when his side
/// made no chance (+0x39); a defeat a point down when the board's
/// confidence (`FUN_007701b2`, [`crate::stock::confidence`]) stands under
/// 70, under 90 on one throw of two, and two more each for extra time and
/// penalties (+0x1d bits 0x80, 0x40); a win a point up, two by more than
/// three goals; a national cup's defeat by a club of a lower league
/// (`FUN_0063e2df`, two at most) six down; a tie decided against him in a
/// cup (kind and bit 0x80000) three down, the national cup's final three
/// more. Within 0 and 100.
fn match_nerves(records: &mut Records, slot: usize, m: &crate::sim::Match, which: usize, random: &mut crate::random::Random) {
    use std::cmp::Ordering;
    let mut nerves = i32::from(records.managers[slot].nerves());
    if m.sides[which].chances == 0 {
        nerves -= 1;
    }
    let (own, other) = (m.goals[which], m.goals[1 - which]);
    let lead = crate::sim::lead(m) * if which == 0 { 1 } else { -1 };
    let level = |records: &Records, at: usize| {
        let (country, number) = (m.ids[at], m.ids[at + 1]);
        let count = records.countries.team_count(usize::from(country));
        match records.countries.kind(usize::from(country)) {
            1 | 2 if (number as i16) < count => records.team(country, number).map_or(0, |t| i32::from(t.level())),
            1 | 2 => 10,
            _ => 0,
        }
        .min(2)
    };
    let (mine, theirs) = (level(records, which * 2), level(records, (1 - which) * 2));
    match own.cmp(&other) {
        Ordering::Less => {
            let confidence = crate::stock::confidence(records, slot);
            if confidence < 70 || confidence < 90 && random.below(2) != 0 {
                nerves -= 1;
            }
            if m.flags & crate::sim::EXTRA != 0 {
                nerves -= 2;
            }
            if m.flags & crate::sim::PENS != 0 {
                nerves -= 2;
            }
            if m.kind & 0x7f00_0000 == NATIONAL_CUP && mine < theirs {
                nerves -= 6;
            }
        }
        Ordering::Greater => {
            nerves += 1;
            if other + 3 < own {
                nerves += 1;
            }
        }
        Ordering::Equal => {}
    }
    let kind = m.kind & 0x7f00_0000;
    if kind != 0 && m.kind & crate::sim::MAY_EXTRA != 0 && lead < 0 {
        nerves -= 3;
        if kind == NATIONAL_CUP && m.kind & 0x3f == NATIONAL_CUP_FINAL {
            nerves -= 3;
        }
    }
    records.managers[slot].set_nerves(nerves.clamp(0, 100) as i16);
}

/// The club and its players let go when the human in `slot` ends his
/// career (`FUN_006d9fa1`, from `FUN_006da0fe` after [`leaving_costs`]):
/// the club's trainer and manager numbers (club +0x8a, +0x8b; team +0xa8)
/// go to nought (`FUN_00409fe7`, `FUN_0040a05d`), and with both gone its
/// extra data's first byte and its human slot (team +0xb5, `FUN_0063a513`
/// → `FUN_0063a548`). Its week's book of abilities ends (`FUN_006436b3`).
/// Each squad player loses his suspension (L+0x66 bit 4 = R+0x26b,
/// `FUN_0074d7e6`), the line-ups' always and never (L+0xb6 = R+0x271 bits
/// 4 and 5, `FUN_00706ddb(0)`, `FUN_00706d66(0)`), R+0x26f bit 6 and the
/// trainer's grievances 0x100, 0x1000 and 0x4000 (`FUN_007717eb`,
/// `FUN_00770942`), his contentment with the trainer raised to a hundred
/// when it stands below (`FUN_007008b9`, `FUN_00700846`). Last, everyone
/// on trial goes back at once (`FUN_0074d27f(club, 1)`).
pub fn release_club(
    records: &mut Records,
    clubs: &mut std::collections::BTreeMap<(usize, usize), crate::season::ClubState>,
    world: &crate::world::World,
    club: (u8, u16),
) {
    const SUSPENDED: u8 = 0x10;
    const PICKS: u8 = 0x30;
    const RETIRING_BIT: u8 = 0x40;
    const GRIEVANCES: u32 = 0x100 | 0x1000 | 0x4000;
    let (country, number) = club;
    let Some(team) = records.team_mut(u16::from(country), number) else { return };
    let human = team.human();
    team.set_humans([0, 0]);
    if human != 0 {
        team.set_human(0);
    }
    let squad = team.players();
    if let Some(extra) = usize::from(human).checked_sub(1).and_then(|i| records.extras.get_mut(i)) {
        extra.put(0x20, 0u8);
    }
    records.clear_abilities_week(human);
    for id in squad {
        let Some(p) = records.player_mut(id) else { continue };
        p.set_away_kind(p.away_kind() & !SUSPENDED);
        p.set_picks(p.picks() & !PICKS);
        p.set_retiring(p.retiring() & !RETIRING_BIT);
        crate::mood::clear_reasons(p, GRIEVANCES);
        if crate::mood::parts(p)[0] < 100 {
            let mut parts = p.contentment();
            parts[0] = 100;
            p.set_contentment(parts);
            p.set_morale(crate::mood::morale(p));
        }
    }
    // Sent back without a word (`FUN_0074d27f`).
    crate::youth::end_club_trials(records, clubs, world, country, number, true);
}

/// The contract's end when the human in `slot` leaves his club
/// (`FUN_006da008(manager, club, flag, 3)`, from `FUN_006da0fe` after
/// [`release_club`]). With `counted` (the career's end passes 1): a club
/// in one of the countries played besides the main one (manager +0x1e
/// among `DAT_00b5cbb4`, `FUN_00676c5d`) takes one off the object's
/// +0x17c9 while it stands above nought, and +0x17ce counts one more
/// (the object's block +0x17bc is the record's +0x19ac). His flat
/// (the private block's +0xc, rec+0x1d0, levels 1 to 7) is sold for 70 %
/// of its price (`DAT_00886584[level]` × `0.7f` at `0x83113c`, cut by
/// `ftol`) into his fortune (+0x98, rec+0x118), its level back to nought
/// (`FUN_006a5d6e`, `FUN_006a5d9f`). Then the club goes: +0x1c to +0x22
/// nought, the record's +0x26 and the object's +0x17dc bits 6 to 8
/// (rec+0x1f1c, `FUN_006a6370(0)`), and +0xa4 (rec+0x19a).
pub fn end_contract(records: &mut Records, slot: usize, counted: bool) {
    end_contract_counting(records, slot, counted.then_some(ENDS_AT));
}

/// The object's +0x17c9 (the record's +0x19b9), the clubs he had abroad;
/// +0x17ce, the contracts he ended; +0x17cc, his dismissals.
const ABROAD_AT: usize = 0x19ac + 0xd;
const ENDS_AT: usize = 0x19ac + 0x12;
pub(crate) const DISMISSALS_AT: usize = 0x19ac + 0x10;

/// [`end_contract`], counting at `count` (the dismissal's
/// `FUN_005dffe7` counts +0x17cc where the goodbye counts +0x17ce).
pub(crate) fn end_contract_counting(records: &mut Records, slot: usize, count: Option<usize>) {
    const FLAT_AT: usize = 0x1c4 + 0xc;
    const FLAT_PRICES: [i32; 8] = [4531, 200_000, 400_000, 600_000, 1_000_000, 1_500_000, 3_000_000, 10_000_000];
    const SOLD_FOR: f32 = 0.7;
    const CLUB_AT: usize = 0x1c;
    const PLAYING_AT: usize = 0x26;
    const STATE_BITS_AT: usize = 0x1f1c;
    const STATE_BITS: u32 = 0x1c0;
    const STATION_AT: usize = 0x19a;
    let more: Vec<i16> = {
        let g = &records.globals;
        let n = usize::try_from(g.more_count()).unwrap_or(0);
        g.more_countries().iter().take(n).copied().collect()
    };
    let Some(m) = records.managers.get_mut(slot) else { return };
    if let Some(at) = count {
        if more.contains(&(m.country() as i16)) && m.get::<u8>(ABROAD_AT) != 0 {
            m.put(ABROAD_AT, m.get::<u8>(ABROAD_AT) - 1);
        }
        m.put(at, m.get::<u8>(at).wrapping_add(1));
    }
    let flat = m.get::<u8>(FLAT_AT);
    if (1..8).contains(&flat) {
        let sold = (f64::from(FLAT_PRICES[usize::from(flat)]) * f64::from(SOLD_FOR)).trunc() as i32;
        m.set_cash(m.cash().wrapping_add(sold));
        m.put(FLAT_AT, 0u8);
    }
    m.put(CLUB_AT, [0u8; 7]);
    m.put(PLAYING_AT, 0u8);
    m.put(STATE_BITS_AT, m.get::<u32>(STATE_BITS_AT) & !STATE_BITS);
    m.put(STATION_AT, 0u8);
}

/// The club's deposits dissolved when the human leaves it at his career's
/// end (`FUN_005e0147(club, 3)`, from `FUN_006da0fe` after
/// [`end_contract`]): bit 2 of the flags sends it to `FUN_00648847`,
/// [`crate::finances::dissolve_all`] at the funds' prices of the day.
pub fn dissolve_deposits(records: &mut Records, club: (u8, u16)) {
    let prices = records.globals.fund_prices();
    let Some(team) = records.team_mut(u16::from(club.0), club.1) else { return };
    crate::finances::dissolve_all(team, prices);
}

/// The table of the human clubs rebuilt (`FUN_00635503`, from
/// `FUN_006da0fe` after [`dissolve_deposits`]): the 32 bytes at
/// `DAT_00b5cbe2` cleared and, walking the humans in their order
/// (`FUN_006a421a`, "GetMitspielerNachReihenfolge", up to `DAT_00b5cbce`),
/// one eight-byte entry for each who stands at a club (+0x1e not nought):
/// the country's byte, the club's number (+0x20) and the manager's number
/// (+0x1a) twice; their count at `DAT_00b5cc02`.
pub fn rebuild_human_clubs(records: &mut Records) {
    const LIST: usize = 0xb5cbe2;
    const COUNT: usize = 0xb5cc02;
    let order = records.globals.order();
    let humans = usize::from(records.globals.humans()).min(order.len());
    let mut list = [0u8; 32];
    let mut count = 0usize;
    for &human in &order[..humans] {
        let Some(m) = usize::try_from(human - 1).ok().and_then(|i| records.managers.get(i)) else { continue };
        if m.country() == 0 || count >= 4 {
            continue;
        }
        let e = &mut list[count * 8..count * 8 + 8];
        e[0] = m.country() as u8;
        e[2..4].copy_from_slice(&m.team().to_le_bytes());
        // The manager's number: the record read from a save leaves +0x1a
        // at nought, so his number in the order stands in for it.
        e[4..6].copy_from_slice(&human.to_le_bytes());
        e[6..8].copy_from_slice(&human.to_le_bytes());
        count += 1;
    }
    records.globals.put(LIST, list);
    records.globals.put::<i16>(COUNT, count as i16);
}

/// What a human's leaving his club writes beside the records: the
/// season's followed clubs, whose trials go back ([`release_club`]), the
/// world they are drawn from, the list of departures waiting to be shown
/// ([`crate::goodbye`]) and the ticker of jobs.
pub struct Farewell<'a> {
    pub clubs: &'a mut std::collections::BTreeMap<(usize, usize), crate::season::ClubState>,
    pub world: &'a crate::world::World,
    pub notices: &'a mut crate::goodbye::Notices,
    pub notes: &'a mut Vec<JobNote>,
}

/// The human in `slot` says goodbye to `club` (`FUN_006da1ac(manager,
/// club, 1, 4, shown)` → `FUN_006da0fe`, at a career's end and when his
/// word to leave stands at the week's start): the club notes his
/// departure for reason 4 (`FUN_005dfec7`), his last station closes
/// ([`left_club`]), leaving costs him ([`leaving_costs`]), the club and
/// its players are let go ([`release_club`]), his contract ends counted
/// ([`end_contract`]), the club's deposits are dissolved, the table of
/// the human clubs is rebuilt and the club goes on the ticker of jobs.
pub fn goodbye(records: &mut Records, f: &mut Farewell, slot: usize, club: (u8, u16), shown: u16) {
    f.notices.post(crate::goodbye::notice(records, slot, club, 4, 3, shown, 0));
    left_club(records, slot, 4);
    leaving_costs(records, slot, club);
    release_club(records, f.clubs, f.world, club);
    end_contract(records, slot, true);
    dissolve_deposits(records, club);
    rebuild_human_clubs(records);
    post_vacancy(f.notes, slot, club, 3);
}

/// One entry of the ticker of jobs (`DAT_00a2e55c`, 0x14 bytes each from
/// +4 behind the count word): its two names (+0, +2 — a manager's number
/// negated), its kind (+4: 3 a career's end, 1, else another text of
/// `CGefaehrdeteJobs` +0x1d68/+0x1d6c/+0x1d70), the club (+6 country
/// byte, +8 number) and the flags at +0xc (told, `FUN_005dfa97`) and
/// +0x10 (the dialog `FUN_004aacc1` lists only entries with it set).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobNote {
    pub first: i16,
    pub second: i16,
    pub kind: i16,
    pub club: (u8, u16),
    pub told: bool,
    pub live: bool,
}

/// The most entries the ticker of jobs takes (`FUN_005df799`'s 0x32).
pub const MOST_JOB_NOTES: usize = 50;

/// The club come free at the career's end of the human in `slot`
/// (`FUN_005df799(club, manager, 3)` on the list at `DAT_00a2e55c`, last
/// in `FUN_006da0fe`): with fewer than fifty entries one more, the
/// manager's number negated at +2, the kind, the club's country (club
/// +0x104) and number (+0x103), both flags cleared. +0 stays as the slot
/// held it; a fresh list holds nought there.
pub fn post_vacancy(notes: &mut Vec<JobNote>, slot: usize, club: (u8, u16), kind: i16) {
    if notes.len() >= MOST_JOB_NOTES {
        return;
    }
    notes.push(JobNote { first: 0, second: -((slot + 1) as i16), kind, club, told: false, live: false });
}

/// The ticker's told entries go (`FUN_00751180` → `FUN_007580f0` on
/// `CGefaehrdeteJobs` at 0xa2e420, its list at +0x13c compacted by
/// `FUN_005df9ab`): every entry whose dword at +0xc is still nought moves
/// up in its order, the told ones drop out, the count follows. The
/// original runs it at the new season (`FUN_006da3a9` case 0) and at each
/// week's turn past the season's first half week (case 1, `DAT_00b5cbd2 !=
/// 0`). Beside it the object's two blocks of 0x11a bytes at +0x20 and
/// +0x528 are zeroed, which nothing here keeps; then `FUN_0074f3da`
/// ([`weigh_humans`]).
pub fn drop_told(notes: &mut Vec<JobNote>) {
    notes.retain(|n| !n.told);
}

/// The ticker in the save: `CDatenWechselliste` at 0xa2e420 (built by
/// `FUN_005dfad0`, 0x644 bytes, the block from its +0x20) holds three
/// lists, the ticker the second at the object's +0x13c, the block's
/// +0x11c: a count word, two bytes nothing writes, and fifty entries.
const CHANGE_LIST: &str = "0xa2e420";
const TICKER: usize = 0x11c;
const NOTE_SIZE: usize = 0x14;
const NOTE_FIRST: usize = 4;

/// The ticker as the save holds it: the counted entries; rows past the
/// count are leftovers of `FUN_005df9ab`'s compaction.
pub fn read_notes(records: &Records) -> Vec<JobNote> {
    let Some(b) = records.block(CHANGE_LIST).filter(|b| b.len() >= TICKER + NOTE_FIRST + MOST_JOB_NOTES * NOTE_SIZE)
    else {
        return Vec::new();
    };
    let word = |at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
    let flag = |at: usize| b[at..at + 4].iter().any(|&x| x != 0);
    let count = usize::try_from(word(TICKER)).unwrap_or(0).min(MOST_JOB_NOTES);
    (0..count)
        .map(|k| TICKER + NOTE_FIRST + k * NOTE_SIZE)
        .map(|e| JobNote {
            first: word(e),
            second: word(e + 2),
            kind: word(e + 4),
            club: (b[e + 6], word(e + 8) as u16),
            told: flag(e + 0xc),
            live: flag(e + 0x10),
        })
        .collect()
}

/// The ticker into the save's block, as the original's object stands at
/// its writing (`FUN_006ed31e`): the count and the counted entries. The
/// bytes the adders leave alone stay as the block held them: the byte
/// behind the country (+7), the word behind the number (+0xa), and the
/// first man of an entry no hire filled (+0: `FUN_005df851` and
/// `FUN_005df799` never write it, `FUN_005df904` only with the live
/// flag). Rows past the count keep the block's too, which stand for the
/// original's leftovers only as far as no compaction moved rows since the
/// block was last written.
pub fn write_notes(records: &mut Records, notes: &[JobNote]) {
    let Some(b) = records.block_mut(CHANGE_LIST).filter(|b| b.len() >= TICKER + NOTE_FIRST + MOST_JOB_NOTES * NOTE_SIZE)
    else {
        return;
    };
    let notes = &notes[..notes.len().min(MOST_JOB_NOTES)];
    b[TICKER..TICKER + 2].copy_from_slice(&(notes.len() as i16).to_le_bytes());
    for (k, n) in notes.iter().enumerate() {
        let e = TICKER + NOTE_FIRST + k * NOTE_SIZE;
        if n.live {
            b[e..e + 2].copy_from_slice(&n.first.to_le_bytes());
        }
        b[e + 2..e + 4].copy_from_slice(&n.second.to_le_bytes());
        b[e + 4..e + 6].copy_from_slice(&n.kind.to_le_bytes());
        b[e + 6] = n.club.0;
        b[e + 8..e + 10].copy_from_slice(&n.club.1.to_le_bytes());
        b[e + 0xc..e + 0x10].copy_from_slice(&u32::from(n.told).to_le_bytes());
        b[e + 0x10..e + 0x14].copy_from_slice(&u32::from(n.live).to_le_bytes());
    }
}

/// A human the other clubs weigh for a post (`FUN_0074f3da`'s list, four
/// entries of ten bytes): his number, his standing (`FUN_006a61e5`, put
/// twice at +2 and +4, the row of [`CHANCES`] each post's roll reads),
/// and the two weights by which a club may want him (+6 and +8; nought
/// none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sought {
    pub human: u16,
    pub standing: i16,
    pub weights: [i16; 2],
}

/// The odds, per cent, that a club takes a manager, by his standing 0…15
/// and the club's class 0…9 (the table at `0x8ab900`, read by
/// `FUN_007523c9` as `[standing * 10 + class]`).
pub const CHANCES: [[u8; 10]; 16] = [
    [10, 10, 10, 0, 0, 0, 0, 0, 0, 0],
    [20, 10, 10, 0, 0, 0, 0, 0, 0, 0],
    [30, 20, 10, 0, 0, 0, 0, 0, 0, 0],
    [40, 30, 10, 0, 0, 0, 0, 0, 0, 0],
    [50, 40, 20, 0, 0, 0, 0, 0, 0, 0],
    [10, 50, 30, 30, 0, 0, 0, 0, 0, 0],
    [10, 50, 40, 40, 20, 0, 0, 0, 0, 0],
    [0, 20, 50, 50, 50, 20, 0, 0, 0, 0],
    [0, 0, 10, 40, 60, 50, 0, 0, 0, 0],
    [0, 0, 0, 20, 40, 60, 20, 10, 0, 0],
    [0, 0, 0, 10, 10, 50, 40, 20, 10, 0],
    [0, 0, 0, 10, 10, 40, 70, 30, 20, 10],
    [0, 0, 0, 5, 10, 30, 80, 40, 30, 20],
    [0, 0, 0, 0, 5, 20, 90, 50, 40, 30],
    [0, 0, 0, 0, 0, 10, 100, 60, 50, 40],
    [0, 0, 0, 0, 0, 10, 100, 70, 60, 50],
];

/// A club's roll whether it takes a manager of `standing` (`FUN_007523c9`):
/// a draw below 100 under the table's odds for its class.
fn takes(random: &mut crate::random::Random, class: i8, standing: i16) -> bool {
    let roll = random.below(100);
    let at = i32::from(class) + i32::from(standing) * 10;
    let chance = usize::try_from(at).ok().and_then(|at| CHANCES.as_flattened().get(at)).copied();
    roll < u32::from(chance.unwrap_or(0))
}

/// The clubs' offers to the humans (`DAT_00a3b218`, cleared at the start
/// of `FUN_0074f3da` by `FUN_0062457c`, filled by `FUN_006245b5`): by the
/// human's number from 1, up to three clubs, each its country, number and
/// kind of offer.
pub type Offers = [Vec<(u8, u16, u16)>; 4];
const OFFERS_MOST: usize = 3;
/// The kind the week's offers carry (`FUN_0074f5b8`'s fourth argument).
const OFFER_KIND: u16 = 3;
/// The days on which clubs offer a post at once (`DAT_00b5cbd4` above
/// 0x77 and below 0xf6).
const OFFERS_FROM: u16 = 0x78;
const OFFERS_TO: u16 = 0xf5;
/// A club's byte by human (its record's +0x344 …, the club object's
/// +0xe01 … as `(&club->f_e00)[human]`, which the offer's own dialog
/// `FUN_0075073a` sets): while set the club offers him nothing.
const OFFERED: usize = 0x344;
/// The league level from which a club offers nothing (club +0x105).
const OFFER_LEVELS: u8 = 10;
/// The year of leaving a club within which it does not take him back,
/// and the longer one after a sacking (reason 3) (`FUN_00750168`).
const BACK_YEARS: i32 = 2;
const BACK_YEARS_SACKED: i32 = 5;
const SACKED: u8 = 3;

/// Whether a human worked at the club too lately to be offered a post
/// there (`FUN_007502ac` → `FUN_00750168`): his club stations from the
/// last back, one at this club left in the season's year less two or
/// later, or less five or later if he was sacked there.
fn too_lately_at(records: &Records, human: u16, (country, number): (u8, u16)) -> bool {
    let Some(car) = usize::from(human).checked_sub(1).and_then(|slot| records.career(slot)) else { return false };
    let year = i32::from(records.globals.start_year());
    let count = car.get(CLUB_STATIONS).copied().map_or(0, usize::from);
    for k in (0..count).rev() {
        let Some(row) = car.get(CLUBS_AT + k * STATION..CLUBS_AT + (k + 1) * STATION) else { continue };
        if row[0] != country || i16::from_le_bytes([row[2], row[3]]) != number as i16 {
            continue;
        }
        let left = i32::from(u16::from_le_bytes([row[0xa], row[0xb]]));
        if left >= year - BACK_YEARS || (left >= year - BACK_YEARS_SACKED && row[0xc] == SACKED) {
            return true;
        }
    }
    false
}

/// The clubs' offers at the week's turn behind the weighing
/// (`FUN_0074f3da` from day 0x78 to 0xf5, `FUN_0074f7bc` over the main
/// country's clubs and then each more country's, `FUN_0074f5b8` for each):
/// a club below level ten with its trainer's post open (no human trainer,
/// trainer nor manager-trainer, club +0x8a, +0x80, +0x7e) or its
/// manager's (no manager-trainer, human manager nor manager, +0x7e,
/// +0x8b, +0x82) rolls for each human on the list, in its order, whom it
/// has not had too lately and has not offered yet, twice under the
/// table's odds — the original sets both rolls on once either post is
/// open — and the first human either roll takes gets its offer
/// (`FUN_006245b5`, three at most). The offers from day 0xf5 to 0x140
/// for next season are [`next_season_offers`].
pub fn offers(records: &Records, list: &[Sought], random: &mut crate::random::Random) -> Offers {
    let mut offers = Offers::default();
    let day = records.globals.day();
    if list.is_empty() || !(OFFERS_FROM..=OFFERS_TO).contains(&day) {
        return offers;
    }
    for country in crate::opponent::played_nations(records) {
        let clubs = records.countries.team_count(usize::from(country)).max(0) as u16;
        for number in 0..clubs {
            let Some(team) = records.team(country, number) else { continue };
            if team.level() >= OFFER_LEVELS {
                continue;
            }
            let ([manager_trainer, trainer, manager], [human_trainer, human_manager]) = (team.staff(), team.humans());
            let mut trainer_open = true;
            let mut manager_open = true;
            if human_trainer != 0 || trainer != 0 {
                trainer_open = false;
            } else if manager_trainer != 0 {
                trainer_open = false;
                manager_open = false;
            }
            if human_manager != 0 || manager != 0 {
                manager_open = false;
            }
            if !trainer_open && !manager_open {
                continue;
            }
            let club = (team.country(), u16::from(team.number()));
            for sought in list {
                let human = sought.human;
                let offered = usize::from(human).checked_sub(1).map_or(0, |k| team.get::<u8>(OFFERED + k));
                if too_lately_at(records, human, club) || offered != 0 {
                    continue;
                }
                let class = team.class() as i8;
                let first = takes(random, class, sought.standing);
                let second = takes(random, class, sought.standing);
                if first || second {
                    if let Some(to) = usize::from(human).checked_sub(1).and_then(|k| offers.get_mut(k))
                        && to.len() < OFFERS_MOST
                    {
                        to.push((club.0, club.1, OFFER_KIND));
                    }
                    break;
                }
            }
        }
    }
    offers
}

/// The days on which clubs offer a post for next season (`DAT_00b5cbd4`
/// above 0xf4 and below 0x141).
const NEXT_FROM: u16 = 0xf5;
const NEXT_TO: u16 = 0x140;
/// The league levels that offer for next season (club +0x105 below 2).
const NEXT_LEVELS: u8 = 2;
/// The human signed to come as trainer, as manager (team +0xae, +0xb0;
/// the club object's +0x8c, +0x8e).
const SIGNED_TRAINER: usize = 0xae;
const SIGNED_MANAGER: usize = 0xb0;
/// A human's word (+0x1f2, the object's +0xbc) that keeps his club from
/// offering while above nought.
const SOUGHT_HELD: usize = 0x1f2;
/// A person's contract years (the pool's +0x2c, `FUN_006317c6`'s +0xe)
/// and the last id it copies; past it the copy is noughts.
const PERSON_YEARS: usize = 0x2c;
const PERSON_LAST: u16 = 0x5db;
/// The post's years at which it is offered for next season.
const LAST_YEAR: i32 = 1;

/// A post's contract years (`FUN_0040a8fe` the trainer's, `FUN_0040a9a0`
/// the manager's): its human's (club +0x8a, +0x8b; his +0x172), else
/// the manager-trainer's, else the post's own man's (+0x7e, then +0x80
/// or +0x82; the person's years), else nought.
fn post_years(records: &Records, human: u8, staff: [u16; 2]) -> i32 {
    if human != 0 {
        return records.managers.get(usize::from(human) - 1).map_or(0, |m| i32::from(m.get::<i16>(SOUGHT_YEARS)));
    }
    let Some(id) = staff.into_iter().find(|&id| id != 0) else { return 0 };
    records
        .persons
        .get(usize::from(id))
        .filter(|_| (1..=PERSON_LAST).contains(&id))
        .map_or(0, |p| i32::from(p.get::<u8>(PERSON_YEARS)))
}

/// Whether a club offers for next season at all (`FUN_0074f81c`): of
/// the top two levels, with no human signed to come (+0xae, +0xb0) and,
/// with a human trainer, not one of more years who is not kept out
/// (his +0x172 above 1, +0x130 nought) nor one whose +0x1f2 is above
/// nought.
fn offers_next(records: &Records, team: &crate::records::Team) -> bool {
    if team.level() >= NEXT_LEVELS || team.get::<i16>(SIGNED_MANAGER) != 0 || team.get::<i16>(SIGNED_TRAINER) != 0 {
        return false;
    }
    let human = team.humans()[0];
    if human == 0 {
        return true;
    }
    let Some(m) = records.managers.get(usize::from(human) - 1) else { return true };
    !(m.get::<i16>(SOUGHT_YEARS) > 1 && m.get::<u8>(SOUGHT_OFF) == 0) && m.get::<i16>(SOUGHT_HELD) <= 0
}

/// The clubs' offers for next season at the week's turn behind the
/// at-once ones (`FUN_0074f3da` from day 0xf5 to 0x140, `FUN_0074faa9`
/// over the main country's clubs and then each more country's,
/// `FUN_0074f8eb` for each, into its own list `DAT_00a3b1c8`): a club
/// that offers at all draws below 100 for each human on the list, in its
/// order, and one drawn under his weight for next season (+8) whom it
/// has not had too lately and has not offered yet is rolled for under
/// the table's odds by each post whose contract runs out with the
/// season (one year left) — the trainer's first —; the first human a
/// roll takes gets its offer (three at most).
pub fn next_season_offers(records: &Records, list: &[Sought], random: &mut crate::random::Random) -> Offers {
    let mut offers = Offers::default();
    let day = records.globals.day();
    if list.is_empty() || !(NEXT_FROM..=NEXT_TO).contains(&day) {
        return offers;
    }
    for country in crate::opponent::played_nations(records) {
        let clubs = records.countries.team_count(usize::from(country)).max(0) as u16;
        for number in 0..clubs {
            let Some(team) = records.team(country, number) else { continue };
            if !offers_next(records, team) {
                continue;
            }
            let club = (team.country(), u16::from(team.number()));
            for sought in list {
                let roll = random.below(100) as i16;
                let human = sought.human;
                let offered = usize::from(human).checked_sub(1).map_or(0, |k| team.get::<u8>(OFFERED + k));
                if roll >= sought.weights[1] || too_lately_at(records, human, club) || offered != 0 {
                    continue;
                }
                let ([manager_trainer, trainer, manager], [human_trainer, human_manager]) = (team.staff(), team.humans());
                let class = team.class() as i8;
                let trainer_ends = post_years(records, human_trainer, [manager_trainer, trainer]) == LAST_YEAR;
                let manager_ends = post_years(records, human_manager, [manager_trainer, manager]) == LAST_YEAR;
                let first = trainer_ends && takes(random, class, sought.standing);
                let second = manager_ends && takes(random, class, sought.standing);
                if first || second {
                    if let Some(to) = usize::from(human).checked_sub(1).and_then(|k| offers.get_mut(k))
                        && to.len() < OFFERS_MOST
                    {
                        to.push((club.0, club.1, OFFER_KIND));
                    }
                    break;
                }
            }
        }
    }
    offers
}

/// A club's offer of a post to a human (`FUN_007565f9`'s entry of 0xec
/// bytes): the club, the kind (+0x2e: nought a post at once, one for next
/// season), what it offers (+4 … +0x2c) and what he asks back (+0x38 …
/// +0x60), and the roles it has him for (+0x2a: bit 0 trainer, bit 1
/// manager).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostOffer {
    pub club: (u8, u16),
    pub kind: u16,
    pub offer: crate::jobs::Terms,
    pub demand: crate::jobs::Terms,
    pub roles: u16,
}

/// Italy and Spain, whose clubs offer by their own row of the amounts.
const OFFER_RICH: [u8; 2] = [0x1c, 0x3f];
const OFFER_RICH_CLASS: usize = 3;
/// The amounts' units: thousands for the salary and the title, hundreds
/// for the point and the cup round (`DAT_00a3b3e4`, `DAT_00a3b3fc`).
const OFFER_UNITS: [i64; 4] = [1000, 100, 100, 1000];
/// The club's figure that cuts or raises the salary (`DAT_00a3b308`,
/// `DAT_00a3b330`, `DAT_00a3b2d8`).
const OFFER_POOR: i64 = 3_000_000;
const OFFER_TIGHT: i64 = 1_000_000;
const OFFER_RICH_FIGURE: i64 = 8_000_000;
/// The team's fans' class (club +0xec), its last season's place (+0x10b)
/// and its season's flags (+0x110): in Europe 0x4000 (`FUN_0069a2e5`),
/// champion 1 (`FUN_0069a161`), a cup run 0x1000 (`FUN_0069a261`),
/// promoted 4 (`FUN_0069a1e1`).
const OFFER_FANS: usize = 0x11c;
const OFFER_LAST_PLACE: usize = 0x134;
const OFFER_FLAGS: usize = 0x110;
const OFFER_FLAG_RAISES: [(u16, i64); 3] = [(0x4000, 14), (0x1, 13), (0x1000, 12)];
const OFFER_PROMOTED: u16 = 0x4;
/// The hardest goal, which trebles the bonus; past it nothing.
const OFFER_GOAL_HARDEST: usize = 11;

/// A club's offer to the human at `slot` (`FUN_007565f9`): the four
/// amounts drawn by the club's class (Italy and Spain 3, else its league
/// level up to 2; the point bonus steps by its count), the bonus a tenth
/// of the title's by a draw below 5 plus 18; the salary cut or raised by
/// the club's figure (`FUN_00621eac`); all by his weight — 70 and twice
/// his standing (`FUN_006a61e5`), raised for a standing past 11 and past
/// 8, for few fans, for Europe, a title and a cup run, for a place among
/// the six without promotion, and by the club's class —; the years by a
/// draw below 100 and his standing, the option by the same draw, the
/// exit clause on a draw below 50 of nought and the roles on two draws
/// below 10 under 6 — a manager with the majority of his club's shares
/// (`FUN_00406b4f`) gets neither option nor roll, exit and both roles;
/// his demand a tenth more, in fives, his years a draw below 2 plus 2.
/// Both are rounded down on the money scale (`FUN_004d425c`). The goal
/// is the club's own season goal (team +0x136); the original blends it
/// for a post at once with the goal its place reaches by the day of the
/// season (`FUN_00776107`, `FUN_0077600e`, `FUN_00775cb7`), not built.
pub fn post_offer(
    records: &Records,
    rules: &crate::season::Rules,
    slot: usize,
    club: (u8, u16),
    kind: u16,
    random: &mut crate::random::Random,
) -> Option<PostOffer> {
    let team = records.team(u16::from(club.0), club.1)?;
    let m = records.managers.get(slot)?;
    let class = if OFFER_RICH.contains(&team.country()) { OFFER_RICH_CLASS } else { usize::from(team.level().min(2)) };
    let mut amount = |item: usize| -> i64 {
        let [base, step, count] = rules.amounts[item].get(class).copied().unwrap_or_default();
        let step = if item == crate::jobs::POINT { count } else { step };
        (i64::from(base) + i64::from(step) * i64::from(random.below(u32::from(count)))) * OFFER_UNITS[item]
    };
    let (mut salary, point, cup, title) = (amount(0), amount(1), amount(2), amount(3));
    let mut bonus = title * 10 / (i64::from(random.below(5)) + 18);
    if bonus == 0 {
        bonus = OFFER_UNITS[1];
    }
    let figure = crate::finances::figure(team, records.globals.fund_prices());
    salary = match figure {
        f if f < -OFFER_POOR => salary * 75 / 100,
        f if f < -OFFER_TIGHT => salary * 9 / 10,
        f if f > OFFER_RICH_FIGURE => salary * 125 / 100,
        f if f > OFFER_TIGHT => salary * 11 / 10,
        _ => salary,
    };
    let standing = i64::from(m.standing());
    let mut weight = standing * 2 + 70;
    if standing > 11 {
        weight = weight * 12 / 10;
    }
    if standing > 8 {
        weight = weight * 12 / 10;
    }
    match team.get::<u8>(OFFER_FANS) {
        0 => weight = weight * 12 / 10,
        1 => weight = weight * 11 / 10,
        _ => {}
    }
    let flags = team.get::<u16>(OFFER_FLAGS);
    for (bit, by) in OFFER_FLAG_RAISES {
        if flags & bit != 0 {
            weight = weight * by / 10;
        }
    }
    let last = team.get::<u8>(OFFER_LAST_PLACE);
    if (1..7).contains(&last) && flags & OFFER_PROMOTED == 0 {
        weight = weight * 11 / 10;
    }
    match team.class() {
        0 => weight += weight / 20 * 3,
        1 => weight += weight / 10,
        2 => weight += weight / 20,
        _ => {}
    }
    bonus = bonus * weight / 100;
    let r = random.below(100);
    let years = match standing {
        s if s < 5 => [(40, 1), (90, 2), (100, 3)],
        s if s < 10 => [(15, 1), (85, 2), (100, 3)],
        _ => [(60, 2), (90, 3), (100, 4)],
    }
    .iter()
    .find(|&&(below, _)| r < below)
    .map_or(2, |&(_, years)| years);
    let mut goal = crate::league::goal(team).max(0) as usize;
    if goal > OFFER_GOAL_HARDEST {
        bonus = 0;
        goal = OFFER_GOAL_HARDEST;
    } else if goal == OFFER_GOAL_HARDEST {
        bonus *= 3;
    }
    let money = [salary * 11 / 10 * weight / 100, point * weight / 100, cup * weight / 100, title * weight / 100, bonus];
    let majority = crate::stock::majority(records, slot);
    let option = match r {
        _ if majority => 0,
        r if r < 50 => 0,
        r if r < 80 => 1,
        _ => 2,
    };
    let exit = random.below(50) == 0 || majority;
    let roles = if majority {
        3
    } else {
        u16::from(random.below(10) < 6) | u16::from(random.below(10) < 6) << 1
    };
    let mut demand = money.map(|v| crate::jobs::round_down(v * 11 / 10 / 5 * 5));
    let years_asked = random.below(2) as i32 + 2;
    // His present contract's money, four fifths of it, is the least he
    // asks (`FUN_00756ed7`, the object's +0x50 … +0x60, after the
    // rounding).
    if m.country() != 0 {
        let pay = [m.pay_fixed(), m.pay_point(), m.cup_premium(), m.title_premium(), m.goal_premium()];
        for (d, p) in demand.iter_mut().zip(pay) {
            *d = (*d).max(i64::from(p / 5 * 4));
        }
    }
    Some(PostOffer {
        club,
        kind,
        offer: crate::jobs::Terms { money: money.map(crate::jobs::round_down), years, goal, option, exit },
        demand: crate::jobs::Terms { money: demand, years: years_asked, goal, option: 0, exit: true },
        roles,
    })
}

/// A manager's state (+0x22) and the byte of his club for next season
/// (+0x130, the object's +0x46): both nought, he stands without a club.
const MANAGER_STATE: usize = 0x22;
const NEXT_CLUB: usize = 0x130;
/// The offers a human is shown at most from the week's list.
const OFFERS_SHOWN: usize = 2;

/// A club open to a clubless human (`DAT_01c482b0`'s entries of 8 bytes,
/// `FUN_00752462`): its country (+0) and number (+2), its class (+5, club
/// +0x13c, the object's +0x113) and whether a roll took it already (+6).
/// The roles byte (+4) is always 3 once a post is open, so the pick's roll
/// below 10 for an entry of neither role (`FUN_00756264`) never comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpenPost {
    club: (u8, u16),
    class: u8,
    taken: bool,
}

/// A person's job's safety (`FUN_006317c6`'s +0xf, the record's +0x2d):
/// past this a club's man counts its post as open to a clubless human.
const OPEN_JOB: usize = 0x2d;
const OPEN_JOB_OVER: u8 = 2;
/// A human's byte (+0x26) set where he is sacked or his move is agreed
/// (`FUN_006a6370`, asked by `FUN_006a63cb`): a reserve team whose first
/// club's human trainer has it is not open.
const LEAVING: usize = 0x26;

/// The clubs open to the clubless humans (`FUN_00752747`): the main
/// country's and then each more country's (`FUN_007527b0`), each club
/// below level ten (`FUN_0063e2df`) in its order (`FUN_00752462`) — but a
/// reserve team whose first club's human trainer has his byte +0x26 set
/// (`FUN_0063e793`, `FUN_006a63cb`) — with its trainer's post free of a
/// human and of a trainer, or held by one whose job's safety is past 2
/// (club +0x8a, +0x80), or the same of its manager's (+0x8b, +0x82); the
/// manager-trainer (+0x7e) is not looked at.
fn open_posts(records: &Records) -> Vec<OpenPost> {
    let past = |id: u16| {
        (1..=PERSON_LAST).contains(&id)
            && records.persons.get(usize::from(id)).is_some_and(|p| p.get::<u8>(OPEN_JOB) > OPEN_JOB_OVER)
    };
    let mut pool = Vec::new();
    for country in crate::opponent::played_nations(records) {
        let clubs = records.countries.team_count(usize::from(country)).max(0) as u16;
        for number in 0..clubs {
            let Some(team) = records.team(country, number) else { continue };
            if team.level() >= OFFER_LEVELS {
                continue;
            }
            if let Ok(first) = u16::try_from(team.linked()[0])
                && let Some(first) = records.team(country, first)
                && first.humans()[0] != 0
                && records.managers.get(usize::from(first.humans()[0]) - 1).is_some_and(|m| m.get::<u8>(LEAVING) == 1)
            {
                continue;
            }
            let ([_, trainer, manager], [human_trainer, human_manager]) = (team.staff(), team.humans());
            let open = (human_trainer == 0 && (trainer == 0 || past(trainer)))
                || (human_manager == 0 && (manager == 0 || past(manager)));
            if open {
                pool.push(OpenPost { club: (country as u8, number), class: team.class(), taken: false });
            }
        }
    }
    pool
}

/// The odds by which a clubless human's roll picks a club's class: by his
/// level, ten bounds the roll below the last word must stay under, the
/// first it does giving the class (`0x8ab9a0`, rows of 0x16 bytes).
const OPEN_ODDS: [[u16; 11]; 16] = [
    [10, 20, 30, 0, 0, 0, 0, 0, 0, 0, 100],
    [20, 30, 40, 0, 0, 0, 0, 0, 0, 0, 100],
    [30, 50, 60, 0, 0, 0, 0, 0, 0, 0, 100],
    [40, 70, 80, 0, 0, 0, 0, 0, 0, 0, 100],
    [50, 90, 110, 0, 0, 0, 0, 0, 0, 0, 110],
    [10, 60, 90, 120, 0, 0, 0, 0, 0, 0, 130],
    [10, 60, 100, 140, 160, 0, 0, 0, 0, 0, 160],
    [10, 30, 80, 130, 180, 200, 0, 0, 0, 0, 200],
    [10, 20, 30, 70, 130, 180, 0, 0, 0, 0, 180],
    [0, 10, 20, 40, 80, 140, 160, 170, 0, 0, 170],
    [0, 0, 10, 20, 30, 80, 120, 140, 150, 0, 150],
    [0, 0, 0, 10, 20, 60, 130, 160, 180, 190, 190],
    [0, 0, 0, 5, 15, 45, 125, 165, 195, 215, 215],
    [0, 0, 0, 0, 5, 25, 115, 165, 205, 235, 235],
    [0, 0, 0, 0, 0, 10, 110, 170, 220, 260, 260],
    [0, 0, 0, 0, 0, 10, 110, 170, 230, 280, 280],
];
/// Below this many leagues in the main country a human's level counts at
/// least as `OPEN_LEAST`; the level that picks class nought outright.
const OPEN_FEW_LEAGUES: i16 = 3;
const OPEN_LEAST: u8 = 5;
const OPEN_ANY: u8 = 99;
/// The rolls a clubless human gets, and the offers he is shown at most:
/// a draw below 2 and 2 more.
const OPEN_ROLLS: usize = 4;
const OPEN_SHOWN_LEAST: u32 = 2;

/// A club for a clubless human of `level` (`FUN_00756264` with roles 3):
/// the class his roll picks, then the first club of it in the pool no
/// roll took yet, which this one takes.
fn pick_open(records: &Records, pool: &mut [OpenPost], level: u8, random: &mut crate::random::Random) -> Option<usize> {
    let main = records.globals.main_country().max(0) as usize;
    let level = if records.countries.leagues(main) < OPEN_FEW_LEAGUES && level < OPEN_LEAST { OPEN_LEAST } else { level };
    let class = if level == OPEN_ANY {
        0
    } else {
        let row = OPEN_ODDS.get(usize::from(level))?;
        let roll = random.below(u32::from(row[10])) as u16;
        row[..10].iter().take_while(|&&bound| bound <= roll).count()
    };
    let at = pool.iter().position(|p| usize::from(p.class) == class && !p.taken)?;
    pool[at].taken = true;
    Some(at)
}

/// The week's offers put to the humans (`FUN_007553a0`, behind
/// `FUN_00751180` in the week's turn). First the humans without a club
/// (state +0x22 and next club +0x130 nought), in their order, from the
/// clubs open to them ([`open_posts`]): each takes a draw below 2 and 2
/// more as the most he is shown and four rolls for a club
/// ([`pick_open`]); a club he worked at too lately (`FUN_00750168`)
/// passes, any other makes its offer ([`post_offer`], kind nought, roles
/// asked 3). Then each human at a club — no talk with his board this
/// week (`FUN_006a8a4b`), no club signed for next season — whom clubs
/// offered a post at once ([`offers`]) gets the terms of the first two
/// (`FUN_00750330` → [`post_offer`]). Not built: a partner club's (team
/// +0x872) offer to its own club's man, his own club's extension
/// (`FUN_007564bd` → `FUN_00757631`), the offers for next season
/// (`FUN_00750528` → `FUN_00750582`), and the offers dialog (step 0x7a,
/// `FUN_006c0102`) for a human at a club; a clubless human's posts go
/// onto his table, which that dialog copies out (`FUN_00751075`), in
/// cycle.rs. A human whose partner club has its posts open is
/// passed by.
pub fn put_offers(
    records: &Records,
    rules: &crate::season::Rules,
    offers: &Offers,
    random: &mut crate::random::Random,
) -> Vec<(usize, Vec<PostOffer>)> {
    let mut put = Vec::new();
    let order = records.globals.order();
    let humans = usize::from(records.globals.humans()).min(order.len());
    let clubless: Vec<usize> = order[..humans]
        .iter()
        .filter_map(|&human| usize::try_from(human - 1).ok())
        .filter(|&slot| records.managers.get(slot).is_some_and(|m| m.get::<u8>(MANAGER_STATE) == 0 && m.get::<u8>(NEXT_CLUB) == 0))
        .collect();
    if !clubless.is_empty() {
        let mut pool = open_posts(records);
        for &slot in &clubless {
            let level = records.managers[slot].level();
            let most = random.below(OPEN_SHOWN_LEAST) as usize + OPEN_SHOWN_LEAST as usize;
            let mut made = Vec::new();
            let mut count = 0;
            for _ in 0..OPEN_ROLLS {
                let Some(at) = pick_open(records, &mut pool, level, random) else { continue };
                let club = pool[at].club;
                if too_lately_at(records, slot as u16 + 1, club) || club.0 == 0 {
                    continue;
                }
                made.extend(post_offer(records, rules, slot, club, 0, random));
                count += 1;
                if count >= most {
                    break;
                }
            }
            if count > 0 {
                put.push((slot, made));
            }
        }
    }
    let played = crate::opponent::played_nations(records);
    for &human in &order[..humans] {
        let Some(slot) = usize::try_from(human - 1).ok() else { continue };
        let Some(m) = records.managers.get(slot) else { continue };
        if m.get::<u8>(MANAGER_STATE) == 0 && m.get::<u8>(NEXT_CLUB) == 0 {
            continue;
        }
        if m.country() != 0 && played.iter().any(|&c| u16::from(c) == m.country()) {
            let partner = records.team(m.country(), m.team()).map_or(-1, |t| t.linked()[0]);
            if let Ok(partner) = u16::try_from(partner)
                && records.team(m.country(), partner).is_some_and(|p| {
                    let ([manager_trainer, trainer, _], [human_trainer, _]) = (p.staff(), p.humans());
                    human_trainer == 0 && trainer == 0 && manager_trainer == 0
                })
            {
                continue;
            }
        }
        let list = offers.get(slot).map_or(&[][..], Vec::as_slice);
        if m.country() == 0 || crate::contract::talk_in_week(records, slot) || m.get::<u8>(NEXT_CLUB) != 0 || list.is_empty() {
            continue;
        }
        let made: Vec<PostOffer> = list
            .iter()
            .take(OFFERS_SHOWN)
            .filter_map(|&(country, number, _)| post_offer(records, rules, slot, (country, number), 0, random))
            .collect();
        if !made.is_empty() {
            put.push((slot, made));
        }
    }
    put
}

/// His contract's years left (manager +0x172, the object's +0x66), his
/// two bytes behind them (+0x178, +0x179; the object's +0x6c, and bit 0
/// of +0x6d, `FUN_007564bd`), his state (+0x22: bits 1 and 2, what the
/// weights look at) and the byte that keeps him out of it all (+0x130,
/// the object's +0x46).
const SOUGHT_YEARS: usize = 0x172;
const SOUGHT_OPEN: usize = 0x178;
const SOUGHT_OPEN_BIT: usize = 0x179;
const SOUGHT_STATE: usize = 0x22;
const SOUGHT_OFF: usize = 0x130;
/// More than this many days at his club before he is weighed.
const SOUGHT_DAYS: i32 = 0x15;
/// The season's result below which his weight trebles rather than
/// doubles (`DAT_00a3b2e8`).
const SOUGHT_POOR: i32 = 5_000_000;

/// The humans weighed at the week's turn (`FUN_0074f3da`, behind the
/// ticker's told jobs in `FUN_00751180`): each in his order (`FUN_006a421a`)
/// who stands at a club more than 21 days (`FUN_006fe28c`) is weighed by
/// his club's standing against its target (`FUN_00775fa0`), its season's
/// result (`FUN_00621f50`) and its league's size (`FUN_00635a8a`)
/// (`FUN_0074fb09`), each part a fourth's roll at 3 or more to pass him
/// by. The list is returned for the clubs' offers on it ([`offers`]).
pub fn weigh_humans(records: &Records, data: &crate::data::Data, random: &mut crate::random::Random) -> Vec<Sought> {
    let mut list = [Sought::default(); 4];
    let mut count = 0usize;
    let order = records.globals.order();
    let humans = usize::from(records.globals.humans()).min(order.len());
    for &human in &order[..humans] {
        let Some(slot) = usize::try_from(human - 1).ok() else { continue };
        let Some(m) = records.managers.get(slot) else { continue };
        if m.country() == 0 || crate::goodbye::days_at_club(records, slot) <= SOUGHT_DAYS {
            continue;
        }
        let Some(team) = records.team(m.country(), m.team()) else { continue };
        if m.get::<u8>(SOUGHT_OFF) != 0 {
            continue;
        }
        let above = crate::league::above_target(records, &data.rules.league, team);
        let result = crate::finances::booked_result(team) as i32;
        let size = crate::standing::league_size(records, team.country(), team.level()).max(1);
        let place = i32::from(team.table_place());
        let state = m.get::<u8>(SOUGHT_STATE);
        let open = m.get::<u8>(SOUGHT_OPEN) != 0 || m.get::<u8>(SOUGHT_OPEN_BIT) & 1 != 0;
        let years = m.get::<i16>(SOUGHT_YEARS);
        let by_money = |w: u16| -> u16 {
            if state & 2 == 0 {
                w
            } else if result < 1 {
                if result < -SOUGHT_POOR { w.wrapping_mul(3) } else { w << 1 }
            } else if w == 0 {
                4
            } else {
                w / 2
            }
        };
        let start = count;
        let mut next = count;
        if years == 1 || open {
            let w = if state & 1 == 0 {
                0
            } else if above >= 4 {
                3
            } else if above >= 1 {
                4
            } else if above == 0 {
                5
            } else if size - 3 < place {
                0xf
            } else {
                6
            };
            let w = by_money(w) as i16;
            if w > 0 && random.below(4) < 3 {
                let weight = (0x708 / size / i32::from(w)) as i16;
                if let Some(e) = list.get_mut(count) {
                    e.weights[1] = weight;
                }
                if weight > 0 && count < list.len() {
                    list[count].human = human as u16;
                    list[count].standing = m.standing() as i16;
                    count += 1;
                }
            }
        }
        if years > 1 || open {
            let w = if state & 1 == 0 {
                0
            } else if above >= 5 {
                0x2d
            } else if above < 3 && place != 1 {
                0
            } else {
                100
            };
            let w = by_money(w) as i16;
            if w > 0 && random.below(4) < 3 {
                let base = if m.get::<u8>(SOUGHT_OPEN) & 0x80 == 0 { 24_000 } else { 0x960 };
                let weight = (base / size / i32::from(w)) as i16;
                if let Some(e) = list.get_mut(start) {
                    e.weights[0] = weight;
                }
                if weight > 0 && start < list.len() {
                    list[start].human = human as u16;
                    list[start].standing = m.standing() as i16;
                    next = start + 1;
                }
            }
        }
        count = count.max(next);
    }
    list[..count.min(list.len())].to_vec()
}

/// The humans' promotions at the season's turn (`FUN_006b4e2f` walking
/// the humans by the count at `DAT_00b5cbce`): each one whose club carries
/// the season's promoted flag — team +0x110's bit 4, `FUN_0069a1e1` —
/// counts it in his career. A promotion is no marked kind, so this is the
/// counter at +0x16 alone: no window entry, no station's mark. What the
/// same function does beside is not kept: the manager object's own tallies
/// of promotions and relegations (the struct's +0x10 and +0x18, through
/// `FUN_0069a0e1` and `FUN_0069a221`), his last club's standing
/// (+0xb5 = `FUN_00775fa0`), the mask off +0xba and the zero at +0xc0, and
/// `FUN_006a4917`.
pub fn promotions(records: &mut Records) {
    for (slot, held) in records.globals.slots().iter().copied().enumerate() {
        if held == 0 {
            continue;
        }
        let (country, number) = {
            let m = &records.managers[slot];
            (m.country(), m.team())
        };
        if country == 0 {
            // The manager stands for no club; `*(short *)(trainer + 0x1e)
            // != 0` is the original's own gate here.
            continue;
        }
        if records.team(country, number).is_some_and(|t| t.get::<u16>(0x110) & crate::promotion::PROMOTED != 0) {
            title(records, slot, country, number, crate::honours::PROMOTION);
        }
    }
}

/// What the season's turn tells a human of his contract (message 0x10b,
/// `CMyStartDialog::FUN_0066aa06`): his club stayed in its league and he
/// hears of the season's new goal (`CVertragskonditionenSaisonwechsel`),
/// or it went up or down and his contract's sums moved with it
/// (`CVertragskonditionenNeu`, its flag 1 on a promotion, 0 on a
/// relegation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeasonTerms {
    Goal,
    Promoted,
    Relegated,
}

/// The sums a contract's fixed pay and pay per point move to
/// (`FUN_0066aa06`): a relegation (`FUN_0069a221`, team +0x110's bit 8)
/// weighs before a promotion (`FUN_0069a1e1`, bit 4) — four fifths of
/// either sum, else six fifths —, each down to tens (`FUN_0067575a` by
/// `DAT_00a3b420`); neither leaves them standing.
pub fn season_sums(flags: u16, fixed: i32, point: i32) -> (SeasonTerms, i32, i32) {
    const TENS: i32 = 10;
    let (terms, fifths) = if flags & crate::promotion::RELEGATED != 0 {
        (SeasonTerms::Relegated, 4)
    } else if flags & crate::promotion::PROMOTED != 0 {
        (SeasonTerms::Promoted, 6)
    } else {
        return (SeasonTerms::Goal, fixed, point);
    };
    let moved = |v: i32| v.wrapping_mul(fifths) / 5 / TENS * TENS;
    (terms, moved(fixed), moved(point))
}

/// The humans the season's turn tells of their contract (`FUN_0066a946`
/// in the new-season block, posting message 0x10b for each): every one
/// with a club whose count at record +0x180 (the manager object's +0x94)
/// stands above one, in the order of the slots. Each one's contract sums
/// move as [`season_sums`] has them, which the original does as his
/// dialog opens; the dialog itself is not built.
pub fn season_terms(records: &mut Records) -> Vec<(usize, SeasonTerms)> {
    let mut told = Vec::new();
    for (slot, held) in records.globals.slots().iter().copied().enumerate() {
        if held == 0 {
            continue;
        }
        let (country, number, count) = {
            let m = &records.managers[slot];
            (m.country(), m.team(), m.unrest_count())
        };
        if country == 0 || count <= 1 {
            continue;
        }
        let flags = records.team(country, number).map_or(0, |t| t.get::<u16>(0x110));
        let m = &mut records.managers[slot];
        let (terms, fixed, point) = season_sums(flags, m.pay_fixed(), m.pay_point());
        m.set_pay_fixed(fixed);
        m.set_pay_point(point);
        told.push((slot, terms));
    }
    told
}

/// One more on the station the manager stands at — its last row, since
/// the original writes through `(byte)(count - 1)` unchecked: with no row
/// of his yet there is nothing to mark.
fn mark_station(car: &mut [u8], kind: u8) {
    let (base, count_at, mark) = match kind {
        1 => (CLUBS_AT, CLUB_STATIONS, WON_CHAMPIONSHIPS),
        4 => (CLUBS_AT, CLUB_STATIONS, WON_CUPS),
        6 | 7 | 8 => (CLUBS_AT, CLUB_STATIONS, WON_EUROPEAN),
        0xb => (NATIONALS_AT, NATIONAL_STATIONS, WON_WORLD),
        0xc => (NATIONALS_AT, NATIONAL_STATIONS, WON_CONTINENTAL),
        _ => (CLUBS_AT, CLUB_STATIONS, WON_OTHER),
    };
    let last = usize::from(car[count_at].wrapping_sub(1));
    if let Some(row) = car.get_mut(base + last * STATION + mark) {
        *row = row.wrapping_add(1);
    }
}

fn word(car: &[u8], at: usize) -> i16 {
    car.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
}

fn store(car: &mut [u8], at: usize, v: i16) {
    if let Some(w) = car.get_mut(at..at + 2) {
        w.copy_from_slice(&v.to_le_bytes());
    }
}

fn bump(car: &mut [u8], at: usize) {
    store(car, at, word(car, at).wrapping_add(1));
}

/// The seasons' pay behind a human (record +0x18a8, the object's
/// +0x1758) and twenty slots of it from +0x18ac; the byte the season
/// clears in the career block (+0x19bf, the object's +0x17cf); a club he
/// is bound for (+0x130 its country, +0x132 its number, the object's
/// +0x46 and +0x48); the flag a clubless contract runs under (+0x156,
/// the object's +0x4a).
const PAY_SEASONS: usize = 0x18a8;
const PAY_SLOTS: usize = 0x18ac;
const PAY_KEPT: i16 = 20;
const SEASON_BYTE: usize = 0x19ac + 0x13;
const BOUND_COUNTRY: usize = 0x130;
const BOUND_NUMBER: usize = 0x132;
const CLUBLESS: usize = 0x156;
/// What staying a year longer gives: marks, the confidence held at the
/// least, and from the third year the club's will (`FUN_00714605(club, 1)`).
const STAY_MARKS: i32 = 5;
const STAY_CONFIDENCE: i16 = 60;
const STAY_WILL: i32 = 60;

/// The level a club plays at in its country (`FUN_0068588b`): the index
/// of the country's league that holds its number, ten when none does.
fn league_level(records: &Records, country: i16, number: i16) -> i16 {
    let Ok(c) = u16::try_from(country) else { return 10 };
    let leagues = records.countries.leagues(usize::from(c));
    (0..leagues)
        .find(|&level| {
            u8::try_from(level)
                .ok()
                .and_then(|l| crate::opponent::League::of(records, c, l))
                .is_some_and(|league| (0..league.teams()).any(|p| league.team(p) == number))
        })
        .unwrap_or(10)
}

/// The level a contract counts with: a club of a country played besides
/// the main one (`FUN_00676c5d`) stands at ten below its first league.
fn counted_level(records: &Records, country: i16, number: i16) -> i16 {
    let level = league_level(records, country, number);
    let g = &records.globals;
    let n = usize::try_from(g.more_count()).unwrap_or(0);
    if level > 0 && g.more_countries().iter().take(n).any(|&c| c == country) { 10 } else { level }
}

/// The humans' year turns at the season's end (`FUN_00624ad4` behind its
/// fold and season points, [`crate::evaluation::close_season`]): one more
/// season in his pay (at twenty the oldest drops out and nineteen stay),
/// the career block's season byte cleared. Without a club a contract
/// under the clubless flag counts a year down and the flag goes at
/// nought. With one whose contract runs on — at least two years left, his
/// club in a league played, no club in a league played he is bound for —
/// a year comes off it, the years at the club count one more, five marks
/// go to his standing's history, the board's confidence stands at sixty at
/// the least, and from the third year his club's will rises by sixty less
/// a quarter of its mood. (The contract's end there, `FUN_005e0163` with
/// its job offers and its eighty marks off when his club left the leagues
/// played, is not built.)
pub fn turn_years(records: &mut Records) {
    for n in 0..usize::from(records.globals.humans()) {
        let Some(m) = records.managers.get_mut(n) else { continue };
        let seasons = m.get::<i16>(PAY_SEASONS).wrapping_add(1);
        if seasons == PAY_KEPT {
            for k in 1..usize::from(PAY_KEPT.unsigned_abs()) {
                let pay = m.get::<i32>(PAY_SLOTS + 4 * k);
                m.put(PAY_SLOTS + 4 * (k - 1), pay);
            }
            m.put(PAY_SLOTS + 4 * 19, 0i32);
            m.put(PAY_SEASONS, PAY_KEPT - 1);
        } else {
            m.put(PAY_SEASONS, seasons);
        }
        m.put(SEASON_BYTE, 0u8);
        let (country, number) = (m.country() as i16, m.team() as i16);
        if country < 1 {
            if m.get::<u8>(CLUBLESS) != 0 {
                let years = m.contract_years().wrapping_sub(1);
                m.set_contract_years(years);
                if years < 1 {
                    m.put(CLUBLESS, 0u8);
                }
            }
            continue;
        }
        let (bound, bound_number) = (m.get::<u8>(BOUND_COUNTRY), m.get::<i16>(BOUND_NUMBER));
        let level = counted_level(records, country, number);
        let bound_level = if bound != 0 { counted_level(records, i16::from(bound), bound_number) } else { 10 };
        let m = &mut records.managers[n];
        if bound_level < 10 || m.contract_years() < 2 || level > 9 {
            continue;
        }
        m.set_contract_years(m.contract_years() - 1);
        m.set_unrest_count(m.unrest_count().wrapping_add(1));
        m.set_standing_marks(m.standing_marks().wrapping_add(STAY_MARKS));
        if m.confidence() < STAY_CONFIDENCE {
            m.set_confidence(STAY_CONFIDENCE);
        }
        if m.unrest_count() > 2 {
            let Some(t) = records.team_mut(country as u16, number as u16) else { continue };
            let by = STAY_WILL - i32::from(t.mood() >> 2);
            t.set_will_to_win((i32::from(t.will_to_win()) + by).clamp(-200, 200) as i16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A relegation takes four fifths of the sums, a promotion gives six,
    /// each down to tens; relegated and promoted at once counts as down.
    #[test]
    fn the_turn_moves_the_contract_sums_with_the_league() {
        assert_eq!(season_sums(0x1, 12_345, 678), (SeasonTerms::Goal, 12_345, 678));
        assert_eq!(season_sums(0x4, 12_345, 678), (SeasonTerms::Promoted, 14_810, 810));
        assert_eq!(season_sums(0x8, 12_345, 678), (SeasonTerms::Relegated, 9_870, 540));
        assert_eq!(season_sums(0xc, 100_000, 5), (SeasonTerms::Relegated, 80_000, 0));
    }

    /// The turn drops the told entries and keeps the rest in their order.
    #[test]
    fn the_turn_drops_the_told_notes() {
        let note = |kind, told| JobNote { first: 0, second: -1, kind, club: (3, 7), told, live: false };
        let mut notes = vec![note(1, true), note(3, false), note(2, true), note(4, false)];
        drop_told(&mut notes);
        assert_eq!(notes, [note(3, false), note(4, false)]);
    }

    /// A career's end puts the club on the ticker of jobs, the manager's
    /// number negated; a full ticker takes nothing more.
    #[test]
    fn a_career_end_puts_the_club_on_the_ticker() {
        let mut notes = Vec::new();
        post_vacancy(&mut notes, 1, (3, 7), 3);
        assert_eq!(notes, [JobNote { first: 0, second: -2, kind: 3, club: (3, 7), told: false, live: false }]);
        notes.resize(MOST_JOB_NOTES, JobNote::default());
        post_vacancy(&mut notes, 0, (1, 1), 3);
        assert_eq!(notes.len(), MOST_JOB_NOTES);
        assert_eq!(notes[MOST_JOB_NOTES - 1], JobNote::default());
    }

    /// The ticker goes into the change list's block and reads back as it
    /// went; an entry no hire filled keeps the first man its row held, as
    /// the original's adders never write him, and a row past the count
    /// keeps its leftovers.
    #[test]
    fn the_ticker_goes_into_the_save_and_back() {
        let mut records = Records::blank();
        let row = |k: usize| TICKER + NOTE_FIRST + k * NOTE_SIZE;
        let b = records.block_mut(CHANGE_LIST).unwrap();
        b[row(1)..row(1) + 2].copy_from_slice(&777i16.to_le_bytes());
        b[row(2) + 2] = 0x55;
        let filled = JobNote { first: 287, second: 26, kind: 2, club: (14, 12), told: false, live: true };
        let open = JobNote { first: 0, second: -2, kind: 3, club: (14, 300), told: true, live: false };
        write_notes(&mut records, &[filled.clone(), open.clone()]);
        let b = records.block(CHANGE_LIST).unwrap();
        assert_eq!(&b[TICKER..TICKER + 2], &[2, 0]);
        assert_eq!(&b[row(0)..row(1)], &[31, 1, 26, 0, 2, 0, 14, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(b[row(2) + 2], 0x55);
        assert_eq!(read_notes(&records), [filled, JobNote { first: 777, ..open }]);
    }

    /// On day 126 a club with an open post rolls twice for the sought
    /// human under its class's odds and offers on either roll; full clubs,
    /// a club that offered him already or that he left last season, and
    /// a day outside the window roll nothing.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn an_open_club_rolls_twice_for_the_sought_human() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        records.globals.set_day(126);
        records.career_mut(0).unwrap()[CLUB_STATIONS] = 0;
        let nations = crate::opponent::played_nations(&records);
        for &country in &nations {
            for number in 0..records.countries.team_count(usize::from(country)) as u16 {
                let team = records.team_mut(country, number).unwrap();
                team.set_staff([0, 1, 1]);
                team.set_level(0);
            }
        }
        let club = (nations[0], 3u16);
        let open = |records: &mut Records, class: u8| {
            let team = records.team_mut(club.0, club.1).unwrap();
            team.set_staff([0; 3]);
            team.set_humans([0; 2]);
            team.set_class(class);
        };
        let sought = |standing| [Sought { human: 1, standing, weights: [0, 5] }];
        let rolled = |records: &Records, list: &[Sought], draws: usize| {
            let mut random = crate::random::Random::new(7);
            let mut after = random.clone();
            for _ in 0..draws {
                after.below(100);
            }
            let offers = offers(records, list, &mut random);
            assert_eq!(random, after, "{draws} draws");
            offers
        };
        assert_eq!(rolled(&records, &sought(14), 0), Offers::default());
        open(&mut records, 6);
        let country = records.team(club.0, club.1).unwrap().country();
        assert_eq!(rolled(&records, &sought(14), 2)[0], [(country, club.1, OFFER_KIND)]);
        open(&mut records, 9);
        assert_eq!(rolled(&records, &sought(0), 2), Offers::default());
        open(&mut records, 6);
        records.team_mut(club.0, club.1).unwrap().put(OFFERED, 1u8);
        assert_eq!(rolled(&records, &sought(14), 0), Offers::default());
        records.team_mut(club.0, club.1).unwrap().put(OFFERED, 0u8);
        let year = records.globals.start_year() - 1;
        let car = records.career_mut(0).unwrap();
        car[CLUB_STATIONS] = 1;
        car[CLUBS_AT..CLUBS_AT + STATION].fill(0);
        car[CLUBS_AT] = country;
        car[CLUBS_AT + 2..CLUBS_AT + 4].copy_from_slice(&(club.1 as i16).to_le_bytes());
        car[CLUBS_AT + 0xa..CLUBS_AT + 0xc].copy_from_slice(&year.to_le_bytes());
        assert_eq!(rolled(&records, &sought(14), 0), Offers::default());
        records.career_mut(0).unwrap()[CLUB_STATIONS] = 0;
        records.globals.set_day(OFFERS_TO + 1);
        assert_eq!(rolled(&records, &sought(14), 0), Offers::default());
    }

    /// On day 250 a club of the top two levels whose trainer's contract
    /// runs out with the season draws below 100 for the sought human and,
    /// under his weight for next season, rolls for the trainer's post
    /// alone; one lower down, one with a man signed to come, a day before
    /// the window draw nothing, an offered human or no weight draws once.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_club_whose_trainer_leaves_offers_for_next_season() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        records.globals.set_day(250);
        records.career_mut(0).unwrap()[CLUB_STATIONS] = 0;
        let nations = crate::opponent::played_nations(&records);
        for &country in &nations {
            for number in 0..records.countries.team_count(usize::from(country)) as u16 {
                records.team_mut(country, number).unwrap().set_level(5);
            }
        }
        records.persons.get_mut(1).unwrap().put::<u8>(PERSON_YEARS, 1);
        let club = (nations[0], 3u16);
        let team = records.team_mut(club.0, club.1).unwrap();
        team.set_level(1);
        team.set_staff([0, 1, 0]);
        team.set_humans([0; 2]);
        team.set_class(6);
        team.put::<u8>(OFFERED, 0);
        let country = team.country();
        let sought = |weight| [Sought { human: 1, standing: 14, weights: [0, weight] }];
        let rolled = |records: &Records, list: &[Sought], draws: usize| {
            let mut random = crate::random::Random::new(7);
            let mut after = random.clone();
            for _ in 0..draws {
                after.below(100);
            }
            let offers = next_season_offers(records, list, &mut random);
            assert_eq!(random, after, "{draws} draws");
            offers
        };
        assert_eq!(rolled(&records, &sought(100), 2)[0], [(country, club.1, OFFER_KIND)]);
        assert_eq!(rolled(&records, &sought(0), 1), Offers::default());
        records.team_mut(club.0, club.1).unwrap().put::<u8>(OFFERED, 1);
        assert_eq!(rolled(&records, &sought(100), 1), Offers::default());
        records.team_mut(club.0, club.1).unwrap().put::<u8>(OFFERED, 0);
        records.team_mut(club.0, club.1).unwrap().put::<i16>(SIGNED_TRAINER, -2);
        assert_eq!(rolled(&records, &sought(100), 0), Offers::default());
        records.team_mut(club.0, club.1).unwrap().put::<i16>(SIGNED_TRAINER, 0);
        records.team_mut(club.0, club.1).unwrap().set_level(2);
        assert_eq!(rolled(&records, &sought(100), 0), Offers::default());
        records.team_mut(club.0, club.1).unwrap().set_level(1);
        records.globals.set_day(NEXT_FROM - 1);
        assert_eq!(rolled(&records, &sought(100), 0), Offers::default());
    }

    /// A human at his club whom a club of the second level offered a post
    /// is put its terms: four draws by the class's counts, 5, 100, 50,
    /// two below 10 for the roles and 2 for his years; of three offers
    /// two; none with his club for next season signed, nor without an
    /// offer.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_human_at_a_club_is_put_the_weeks_offer() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let rules = crate::season::Rules::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        records.globals.set_day(133);
        records.globals.set_week_start(133);
        let slot = records.globals.order()[0] as usize - 1;
        records.managers[slot].put(NEXT_CLUB, 0u8);
        let country = crate::opponent::played_nations(&records)[0] as u8;
        let own = (records.managers[slot].country(), records.managers[slot].team());
        let number = (0..20u16).find(|&n| (u16::from(country), n) != own).unwrap();
        records.team_mut(u16::from(country), number).unwrap().set_level(1);
        let mut offers = Offers::default();
        offers[slot].push((country, number, OFFER_KIND));
        let majority = crate::stock::majority(&records, slot);
        let expect = |records: &Records, offers: &Offers, times: usize| {
            let mut random = crate::random::Random::new(11);
            let mut after = random.clone();
            for _ in 0..times {
                for item in 0..4 {
                    after.below(u32::from(rules.amounts[item][1][2]));
                }
                for range in [5, 100, 50] {
                    after.below(range);
                }
                if !majority {
                    after.below(10);
                    after.below(10);
                }
                after.below(2);
            }
            let put = put_offers(records, &rules, offers, &mut random);
            assert_eq!(random, after, "{times} offers' draws");
            put
        };
        let put = expect(&records, &offers, 1);
        assert_eq!(put.len(), 1);
        let (to, made) = &put[0];
        assert_eq!((*to, made.len(), made[0].club, made[0].kind), (slot, 1, (country, number), 0));
        let [base, step, count] = rules.amounts[0][1];
        let salary = (i64::from(base)..=i64::from(base) + i64::from(step) * i64::from(count)).map(|s| s * 1000);
        assert!(made[0].offer.money[0] > 0 && made[0].offer.money[0] < salary.max().unwrap() * 4, "{:?}", made[0]);
        assert!((2..=3).contains(&made[0].demand.years) && (1..=4).contains(&made[0].offer.years));
        offers[slot].push((country, number + 1, OFFER_KIND));
        offers[slot].push((country, number + 2, OFFER_KIND));
        assert_eq!(expect(&records, &offers, 2)[0].1.len(), 2);
        records.managers[slot].put(NEXT_CLUB, country);
        assert!(expect(&records, &offers, 0).is_empty());
        records.managers[slot].put(NEXT_CLUB, 0u8);
        offers[slot].clear();
        assert!(expect(&records, &offers, 0).is_empty());
    }

    /// A human without a club takes a draw below 2 for the most he is
    /// shown and is offered the posts of the clubs of the class his level
    /// picks (99: class nought, no roll), in their order; a club whose
    /// trainer and manager stand safe in their jobs is not open to him.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_clubless_human_is_put_the_open_posts() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let rules = crate::season::Rules::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = records.globals.order()[0] as usize - 1;
        let human = slot as u16 + 1;
        let own = (records.managers[slot].country(), records.managers[slot].team());
        records.managers[slot].put(MANAGER_STATE, 0u8);
        records.managers[slot].put(NEXT_CLUB, 0u8);
        records.managers[slot].set_level(OPEN_ANY);
        let country = crate::opponent::played_nations(&records)[0];
        let count = records.countries.team_count(usize::from(country)) as u16;
        for number in 0..count {
            records.team_mut(country, number).unwrap().set_class(1);
        }
        let mut picked = (0..count).filter(|&n| {
            let team = records.team(country, n).unwrap();
            (country, n) != own && team.level() < OFFER_LEVELS && team.linked()[0] < 0 && !too_lately_at(&records, human, (country as u8, n))
        });
        let (safe, a, b) = (picked.next().unwrap(), picked.next().unwrap(), picked.next().unwrap());
        for (n, staff) in [(safe, [0, 1, 2]), (a, [0, 0, 0]), (b, [0, 0, 0])] {
            let team = records.team_mut(country, n).unwrap();
            team.set_class(0);
            team.set_staff(staff);
            team.set_humans([0, 0]);
        }
        for id in [1, 2] {
            records.persons[id].put::<u8>(OPEN_JOB, OPEN_JOB_OVER);
        }
        let mut random = crate::random::Random::new(11);
        let mut after = random.clone();
        after.below(2);
        for n in [a, b] {
            post_offer(&records, &rules, slot, (country as u8, n), 0, &mut after);
        }
        let put = put_offers(&records, &rules, &Offers::default(), &mut random);
        assert_eq!(random, after);
        let clubs: Vec<_> = put[0].1.iter().map(|o| o.club).collect();
        assert_eq!((put.len(), put[0].0, clubs), (1, slot, vec![(country as u8, a), (country as u8, b)]));
    }

    /// The kept saves' own table of the human clubs comes back byte for
    /// byte when rebuilt; with the human at no club it empties.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_human_clubs_table_is_rebuilt_as_the_game_keeps_it() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        for name in ["A", "A2", "S2c", "S2late3", "SeasonEnd364", "NewSeason000"] {
            let mut records = Records::from_save(Save::read(&keeps.join(format!("{name}.an3"))).unwrap()).unwrap();
            let kept: [u8; 32] = records.globals.get(0xb5cbe2);
            let count: i16 = records.globals.get(0xb5cc02);
            assert!(count > 0, "{name}: a human at a club");
            rebuild_human_clubs(&mut records);
            assert_eq!(records.globals.get::<[u8; 32]>(0xb5cbe2), kept, "{name}: the table");
            assert_eq!(records.globals.get::<i16>(0xb5cc02), count, "{name}: the count");
            for m in &mut records.managers {
                m.set_country(0);
            }
            rebuild_human_clubs(&mut records);
            assert_eq!(records.globals.get::<[u8; 32]>(0xb5cbe2), [0; 32]);
            assert_eq!(records.globals.get::<i16>(0xb5cc02), 0);
        }
    }

    /// The kept day-63 save's human manager: a championship, a cup, the
    /// finalist's part of it and a supercup land in his own record — the
    /// marked ones in its window of titles with the kind, the season, his
    /// club's country and number, and on the mark of the one club station
    /// he stands at; every kind in its own counter; the finalist's part
    /// nowhere but its counter; the championship once more in the
    /// manager's own count of titles. Nothing else in the block moves, and
    /// with the window full a title drops the oldest entry out.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_title_lands_in_the_humans_own_record() {
        use crate::honours::{CHAMPIONSHIP, CUP, CUP_FINALIST, SUPERCUP};
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = || Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let records = read();
        let slot = records.globals.slots().iter().position(|&s| s > 0).unwrap();
        let human = u8::try_from(slot + 1).unwrap();
        let (country, number) = (records.managers[slot].country(), records.managers[slot].team());
        let team = records.team(country, number).expect("the human's club");
        assert_eq!(team.humans()[1], human, "the club names slot {human} as its manager");
        let (club, club_number) = (team.country(), team.number());
        let season = records.globals.seasons();
        let before: Vec<u8> = records.career(slot).unwrap().to_vec();
        let titles = records.managers[slot].titles();

        let mut ours = read();
        title(&mut ours, slot, country, number, CHAMPIONSHIP);
        let car = ours.career(slot).unwrap().to_vec();
        assert_eq!(word(&car, 0x0), 1, "the championship's counter");
        assert_eq!(word(&car, TOTAL), 1);
        assert_eq!(word(&car, WINDOW_COUNT), 1);
        let entry = [CHAMPIONSHIP, 0, season as u8, (season >> 8) as u8, club, 0, club_number, 0];
        assert_eq!(&car[ENTRIES..ENTRIES + ENTRY], &entry, "the title in the window");
        assert_eq!(car[CLUBS_AT + WON_CHAMPIONSHIPS], 1, "the station's mark");
        assert_eq!(ours.managers[slot].titles()[0], titles[0] + 1, "the manager's own count");
        still_the_same(&before, &car, &[0..2, WINDOW_COUNT..WINDOW_COUNT + 2, TOTAL..TOTAL + 2, ENTRIES..ENTRIES + ENTRY, CLUBS_AT + WON_CHAMPIONSHIPS..CLUBS_AT + WON_CHAMPIONSHIPS + 1]);

        title(&mut ours, slot, country, number, CUP);
        title(&mut ours, slot, country, number, CUP_FINALIST);
        title(&mut ours, slot, country, number, SUPERCUP);
        let car = ours.career(slot).unwrap().to_vec();
        assert_eq!((word(&car, 0x2), word(&car, 0x4), word(&car, 0x6)), (1, 1, 1), "the counters of the cup, the finalist and the supercup");
        assert_eq!(word(&car, WINDOW_COUNT), 3, "the finalist counts in no window");
        assert_eq!(word(&car, TOTAL), 3);
        assert_eq!(car[ENTRIES + ENTRY], CUP);
        assert_eq!(car[ENTRIES + 2 * ENTRY], SUPERCUP);
        assert_eq!(
            (car[CLUBS_AT + WON_CHAMPIONSHIPS], car[CLUBS_AT + WON_CUPS], car[CLUBS_AT + WON_OTHER]),
            (1, 1, 1),
            "one title of each kind on his station"
        );
        assert_eq!(ours.managers[slot].titles()[0], titles[0] + 1, "only a championship lifts it");

        // The window at its fiftieth: the oldest entry gives way.
        let mut full = read();
        let second: Vec<u8> = {
            let car = full.career_mut(slot).unwrap();
            car[WINDOW_COUNT..WINDOW_COUNT + 2].copy_from_slice(&49i16.to_le_bytes());
            for k in 0..50 {
                car[ENTRIES + k * ENTRY] = u8::try_from(k + 1).unwrap();
            }
            car[ENTRIES + ENTRY..ENTRIES + 2 * ENTRY].to_vec()
        };
        title(&mut full, slot, country, number, CUP);
        let car = full.career(slot).unwrap().to_vec();
        assert_eq!(word(&car, WINDOW_COUNT), 49, "the count back below its fifty");
        assert_eq!(word(&car, TOTAL), 1);
        assert_eq!(&car[ENTRIES..ENTRIES + ENTRY], &second[..ENTRY], "the oldest gone, the rest one on");
        assert_eq!(car[ENTRIES + 48 * ENTRY], CUP, "the new title where `+0x22 + count * 8` puts it");
        assert_eq!(car[ENTRIES + 49 * ENTRY], 50, "the window's stale tail, as the original leaves it");
    }

    /// The season's books put the human's club up: he counts the promotion
    /// in his own career — its counter at +0x16 alone. A promotion is no
    /// marked kind, so the window of titles stays as it was, the station's
    /// marks stay as they were, and the manager's own count of titles stays
    /// with a championship's. Without the flag on his club nothing of his
    /// record moves at all.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_promotion_counts_in_the_humans_own_career() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = || Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let records = read();
        let slot = records.globals.slots().iter().position(|&s| s > 0).unwrap();
        let (country, number) = (records.managers[slot].country(), records.managers[slot].team());
        assert_eq!(records.team(country, number).unwrap().get::<u16>(0x110) & crate::promotion::PROMOTED, 0, "no kept save has the human's club going up");
        drop(records);

        // No flag, no credit.
        let mut ours = read();
        let before: Vec<u8> = ours.career(slot).unwrap().to_vec();
        let titles = ours.managers[slot].titles();
        promotions(&mut ours);
        still_the_same(&before, ours.career(slot).unwrap(), &[]);
        assert_eq!(ours.managers[slot].titles(), titles);

        // The season's flag on, once and then again.
        let flags = ours.team(country, number).unwrap().get::<u16>(0x110);
        ours.team_mut(country, number).unwrap().put::<u16>(0x110, flags | crate::promotion::PROMOTED);
        promotions(&mut ours);
        let car = ours.career(slot).unwrap().to_vec();
        assert_eq!(word(&car, 0x16), 1, "the promotion's counter");
        assert_eq!(word(&car, WINDOW_COUNT), word(&before, WINDOW_COUNT), "no title in the window");
        assert_eq!(word(&car, TOTAL), word(&before, TOTAL));
        still_the_same(&before, &car, &[0x16..0x18]);
        assert_eq!(ours.managers[slot].titles(), titles, "only a championship lifts it");
        promotions(&mut ours);
        assert_eq!(word(ours.career(slot).unwrap(), 0x16), 2);
    }

    /// The kept day-63 save's human steps down from his club: his one club
    /// station is closed with today's date, reason 4, his two running
    /// figures and the sum of his nine marks, taken after the season's
    /// youth and service marks went into his honour marks; the count of
    /// stepping down goes up, nothing else in the record moves. A
    /// dismissal (reason 3) counts on the other counter.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn leaving_the_club_closes_his_station() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = ours.globals.slots().iter().position(|&s| s > 0).unwrap();
        let before = ours.career(slot).unwrap().to_vec();
        assert_eq!(before[CLUB_STATIONS], 1, "one club station");
        let m = &mut ours.managers[slot];
        m.set_youth_marks(7);
        m.set_service_marks(11);
        let honour = m.honour_marks();
        m.set_station_figures([0x123, -5]);
        left_club(&mut ours, slot, 4);
        let m = &ours.managers[slot];
        assert_eq!((m.youth_marks(), m.service_marks(), m.honour_marks()), (0, 0, honour + 18));
        let sum: i32 = crate::evaluation::marks(&ours, m, slot + 1).iter().sum();
        let car = ours.career(slot).unwrap().to_vec();
        let row = &car[CLUBS_AT..CLUBS_AT + STATION];
        let [d, mo, y] = ours.globals.date();
        assert_eq!((row[8], row[9], u16::from_le_bytes([row[0xa], row[0xb]])), (d as u8, mo as u8, y));
        assert_eq!(row[0xc], 4);
        assert_eq!(i16::from_le_bytes([row[0xe], row[0xf]]), 0x123);
        assert_eq!(i16::from_le_bytes([row[0x10], row[0x11]]), -5);
        assert_eq!(i32::from_le_bytes(row[0x14..0x18].try_into().unwrap()), sum);
        assert_eq!(word(&car, STEPPED_DOWN), word(&before, STEPPED_DOWN) + 1);
        still_the_same(&before, &car, &[STEPPED_DOWN..STEPPED_DOWN + 2, CLUBS_AT + 8..CLUBS_AT + 0x18]);
        left_club(&mut ours, slot, 3);
        let car = ours.career(slot).unwrap();
        assert_eq!(word(car, DISMISSED), word(&before, DISMISSED) + 1);
        assert_eq!(car[CLUBS_AT + 0xc], 3);
    }

    /// The kept day-63 save's human leaves his club: 10 standing marks
    /// and 8 nerves go, 40 marks once his club stands in the relegation
    /// places; the nerves stop at nought.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn leaving_the_club_costs_standing_and_nerves() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = ours.globals.slots().iter().position(|&s| s > 0).unwrap();
        let m = &ours.managers[slot];
        let club = (m.country() as u8, m.team() as u16);
        let league = {
            let t = ours.team(club.0.into(), club.1).unwrap();
            crate::opponent::League::of(&ours, t.country().into(), t.level()).unwrap()
        };
        let (teams, down) = (league.teams() as u8, league.relegations() as u8);
        assert!(down > 0, "the league sends some down");
        let set_place = |r: &mut Records, place: u8| {
            let t = r.teams.iter_mut().find(|t| (t.country(), t.number() as u16) == club).unwrap();
            t.set_table_place(place);
        };
        set_place(&mut ours, teams - down);
        ours.managers[slot].set_nerves(50);
        let marks = ours.managers[slot].standing_marks();
        leaving_costs(&mut ours, slot, club);
        assert_eq!((ours.managers[slot].standing_marks(), ours.managers[slot].nerves()), (marks - 10, 42));
        set_place(&mut ours, teams - down + 1);
        ours.managers[slot].set_nerves(5);
        leaving_costs(&mut ours, slot, club);
        assert_eq!((ours.managers[slot].standing_marks(), ours.managers[slot].nerves()), (marks - 50, 0));
    }

    /// The kept save A's human plays in his own squad (player 17001, his
    /// slot's): leaving the club takes him out of the squad, the line-up
    /// and the bench, his club's bytes kept, and he plays no more; the
    /// others stay in their order.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn leaving_the_club_takes_the_player_manager_out_of_its_squad() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = ours.globals.slots().iter().position(|&s| s > 0).unwrap();
        let m = &ours.managers[slot];
        let club = (m.country() as u8, m.team() as u16);
        let own = PLAYER_MANAGERS + slot as u16 + 1;
        let team = ours.team_mut(club.0.into(), club.1).unwrap();
        let before = team.players();
        assert!(before.contains(&own), "A's human plays in his squad");
        let mut lineup = team.lineup();
        lineup[10] = own;
        team.set_lineup(lineup);
        let mut bench = team.bench();
        bench[0] = own;
        team.set_bench(bench);
        ours.managers[slot].set_playing(1);
        leaving_costs(&mut ours, slot, club);
        let team = ours.team(club.0.into(), club.1).unwrap();
        let rest: Vec<u16> = before.iter().copied().filter(|&id| id != own).collect();
        assert_eq!(team.players(), rest);
        assert!(!team.lineup().contains(&own) && !team.bench().contains(&own));
        assert_eq!(ours.player(own).unwrap().club(), [club.0, club.1 as u8]);
        assert_eq!(ours.managers[slot].playing(), 0);
    }

    /// The kept save A's human ends his career: his club has no human left
    /// in it, its slot and extra data free, and a suspended, always-picked
    /// player with the trainer's grievances and his trust in him low gets
    /// his suspension, pick and grievances lifted and his trust back to a
    /// hundred.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn ending_the_career_releases_the_club_and_its_players() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let slot = ours.globals.slots().iter().position(|&s| s > 0).unwrap();
        let m = &ours.managers[slot];
        let club = (m.country() as u8, m.team() as u16);
        let human = ours.team(club.0.into(), club.1).unwrap().human();
        assert_eq!(usize::from(human), slot + 1);
        let id = ours.team(club.0.into(), club.1).unwrap().players()[0];
        let p = ours.player_mut(id).unwrap();
        p.set_away_kind(p.away_kind() | 0x10);
        p.set_picks(p.picks() | 0x20);
        p.set_flags(p.flags() | 0x100 | 0x4000 | 0x4);
        let mut parts = p.contentment();
        parts[0] = 70;
        p.set_contentment(parts);
        let mut clubs = std::collections::BTreeMap::new();
        release_club(&mut ours, &mut clubs, &data.world, club);
        let t = ours.team(club.0.into(), club.1).unwrap();
        assert_eq!((t.humans(), t.human()), ([0, 0], 0));
        assert_eq!(ours.extras[slot].get::<u8>(0x20), 0);
        let p = ours.player(id).unwrap();
        assert_eq!((p.away_kind() & 0x10, p.picks() & 0x30), (0, 0));
        assert_eq!(p.flags() & (0x100 | 0x1000 | 0x4000 | 0x4), 0x4, "only the trainer's three go");
        assert_eq!(p.contentment()[0], 100);
        assert_eq!(p.morale(), crate::mood::morale(p));
    }

    /// The kept save A's human ends his career with a flat at level 1:
    /// he gets 139,999 for it (200,000 × 0.7f, cut), the flat goes, his
    /// club fields are nought and his career count of ends one more.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn ending_the_contract_sells_the_flat_and_clears_the_club() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = ours.globals.slots().iter().position(|&s| s > 0).unwrap();
        let m = &mut ours.managers[slot];
        assert_ne!(m.country(), 0);
        m.put(0x1d0, 1u8);
        let (cash, ends) = (m.cash(), m.get::<u8>(0x19be));
        let before = m.bytes().to_vec();
        end_contract(&mut ours, slot, true);
        let m = &ours.managers[slot];
        assert_eq!(m.cash(), cash + 139_999);
        assert_eq!((m.get::<u8>(0x1d0), m.country(), m.team(), m.status()), (0, 0, 0, 0));
        assert_eq!(m.get::<u8>(0x19be), ends + 1);
        still_the_same(&before, m.bytes(), &[0x1c..0x23, 0x26..0x27, 0x118..0x11c, 0x19a..0x19b, 0x1d0..0x1d1, 0x19b9..0x19ba, 0x19be..0x19bf, 0x1f1c..0x1f1d]);
    }

    /// Only the bytes in `touched` differ.
    fn still_the_same(before: &[u8], after: &[u8], touched: &[std::ops::Range<usize>]) {
        for (i, (a, b)) in before.iter().zip(after).enumerate() {
            assert!(a == b || touched.iter().any(|r| r.contains(&i)), "byte {i:#x} moved, {a:#x} → {b:#x}");
        }
    }

    /// The original's turn from SeasonEnd364 to NewSeason000: the human's
    /// contract runs on, so a year comes off it, his years at the club
    /// count one more, one more season stands in his pay and the career
    /// block's season byte is clear and five marks go to his standing's
    /// history, as NewSeason000 has them (its confidence moves again as
    /// the new season opens).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_turns_the_human_s_contract_a_year_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        if !keeps.join("SeasonEnd364.an3").exists() || !keeps.join("NewSeason000.an3").exists() {
            eprintln!("no SeasonEnd364 or NewSeason000 among the saves");
            return;
        }
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (load("SeasonEnd364.an3"), load("NewSeason000.an3"));
        turn_years(&mut ours);
        let (x, y) = (&ours.managers[0], &theirs.managers[0]);
        assert_eq!(
            (x.contract_years(), x.unrest_count(), x.get::<i16>(PAY_SEASONS), x.get::<u8>(SEASON_BYTE)),
            (y.contract_years(), y.unrest_count(), y.get::<i16>(PAY_SEASONS), y.get::<u8>(SEASON_BYTE))
        );
        assert_eq!((x.contract_years(), x.unrest_count(), x.standing_marks()), (1, 2, 5));
        assert_eq!(x.standing_marks(), y.standing_marks(), "five marks for the year stayed");
    }

    /// Save A's human (Union, 14/84) loses away without a chance: his
    /// nerves lose the point for no chance and, as the board's confidence
    /// stands, one for the defeat — on a throw of two between 70 and 90,
    /// the throw drawn only there; a 5:0 win at home lifts them two.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_defeat_without_a_chance_costs_the_human_his_nerves() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = usize::from(records.team(14, 84).unwrap().human()) - 1;
        records.managers[slot].set_nerves(50);
        let confidence = crate::stock::confidence(&records, slot);
        let mut m = crate::sim::Match { ids: [14, 8, 14, 84], goals: [1, 0], nat_bits: 2, ..Default::default() };
        m.sides[0].chances = 3;
        let (mut random, mut twin) = (crate::random::Random::new(7), crate::random::Random::new(7));
        nerves_after_walk(&mut records, &[m], &mut random);
        let lost = confidence < 70 || confidence < 90 && twin.below(2) != 0;
        assert_eq!(records.managers[slot].nerves(), 50 - 1 - i16::from(lost), "confidence {confidence}");
        assert_eq!(random, twin, "a throw only between 70 and 90");
        let m = crate::sim::Match { ids: [14, 84, 14, 8], goals: [5, 0], nat_bits: 1, ..Default::default() };
        records.managers[slot].set_nerves(50);
        let mut m = m;
        m.sides[0].chances = 4;
        nerves_after_walk(&mut records, &[m], &mut random);
        assert_eq!(records.managers[slot].nerves(), 52);
    }
}
