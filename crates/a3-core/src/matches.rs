//! The league matchdays of a running season: every game the league blocks
//! still hold open on a calendar day is scored here and written back where
//! the original's played matches put them. The 3D match of the human's club
//! is out of the replica's scope, so its games are scored like the others.

use crate::calendar::Calendar;
use crate::cards;
use crate::individual::IndividualTables;
use crate::finances::CLUB_TO_TEAM;
use crate::opponent::{CUPS_AT, League, PAIRING, PAIRINGS, cup_pairings};
use crate::random::Random;
use crate::records::{PLANNER_DAYS, PLANNER_ENTRY, Records, Team};
use crate::report;
use crate::season::Season;
use crate::settlement;
use crate::sim;
use crate::statistics::{self, ALL};
use crate::tickets;
use crate::world::{self, World};

/// The stadiums (`0x1a48138[index]`), and the capacity within.
const STADIUM_AT: u32 = 0x1a48138;
const CAPACITY: usize = 0x3c;
/// The plan's attendance and its season-ticket holders (club +0x120,
/// +0x124), and the gate money booked match by match — the league's in
/// club +0x230, the cup's in +0x234, against the cup's planned gate at
/// +0x12c, a money and not a crowd.
const PLAN_ATTENDANCE: usize = 0x120;
const PLAN_SEASON_TICKETS: usize = 0x124;
const BOOKED_LEAGUE: usize = 0x230;
#[cfg(test)]
const BOOKED_CUP: usize = 0x234;

/// Strengths to reckon by when a team's record (G+0xb8) carries none: the
/// goalkeeper, defenders, midfield and attack in tenths, attack and hold
/// even so the luck alone makes the goals.
pub(crate) const EVEN: [i16; 4] = [340; 4];
/// The home side's edge, in the strengths' tenths.
pub(crate) const HOME_EDGE: i32 = 50;
/// How much the difference of the strengths is worth a goal.
const GOAL_UNITS: i32 = 200;

/// Play the games of the season's day: for every country the game follows,
/// every league whose calendar row holds this day as one of its matchdays
/// and has not played that matchday yet gets its pairs scored, and so does
/// the country's cup when the day is one of its rounds. The leagues that
/// played, by country and level, and the human clubs whose matches left
/// them a report. `listed` is the day's match list ([`list_day`]) the
/// original plays (`FUN_00710839` on the buffer at `0x1baf714`): its
/// leagues' matches stand in one row ([`walk_row`]) that the pre-match
/// walk and the minutes play together before any is settled
/// (`FUN_006f38b0`: `FUN_006ef296`, then `FUN_006f352e`), each taking
/// its goals and half from there and its doping control from the
/// walk's picks; a league left off it scores its pairs as before and
/// has no control. `nations` are the matches of the nations the list
/// drew ([`list_day_row`]), a tournament's group day's.
pub fn play_day(records: &mut Records, data: &crate::data::Data, season: &mut Season, listed: &[Listed], nations: Vec<sim::Match>) -> MatchDay {
    let (world, calendar) = (&data.world, &data.calendar);
    let day = season.day;
    crate::player_rankings::arm(records);
    // What the walk logged of the human matches: the commentary's posts,
    // the elevens laid and the chances, which the match screen replays.
    let ((day_row, spans, cup_spans, mut posted, mut notices), log) =
        crate::live::recording(|| walk_day(records, data, day, listed, nations, &mut season.random));
    let mut sides: Vec<[(u8, i16); 2]> = day_row.iter().map(|m| [(m.ids[0] as u8, m.ids[1] as i16), (m.ids[2] as u8, m.ids[3] as i16)]).collect();
    let logs = day_row
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let walked = crate::live::Walked::of(m);
            crate::live::Walked {
                league: spans.iter().find(|(_, at)| at.contains(&k)).map(|&(league, _)| league),
                posts: log.posts.iter().filter(|(s, _)| *s == walked.sides).map(|(_, p)| p.clone()).collect(),
                lined: log.lined.iter().filter(|(s, _)| *s == walked.sides).map(|(_, l)| l.clone()).collect(),
                chances: log.chances.iter().filter(|(s, ..)| *s == walked.sides).map(|&(_, at, c)| (at, c)).collect(),
                boxes: log.boxes.iter().filter(|(s, ..)| *s == walked.sides).map(|&(_, at, c)| (at, c)).collect(),
                penalties: log.penalties.iter().filter(|(s, ..)| *s == walked.sides).map(|&(_, at, b)| (at, b)).collect(),
                takers: log.takers.iter().find(|(s, ..)| *s == walked.sides).map(|(_, at, t)| (*at, t.clone())),
                cards: log.cards.iter().filter(|(s, ..)| *s == walked.sides).map(|&(_, at, b)| (at, b)).collect(),
                ..walked
            }
        })
        .collect();
    // The trainer's interview the settlement owes the day's league
    // matches (dialog 444): its walk of the row (`FUN_006f0efd` →
    // `FUN_0072868d`) rolls every such match's four question sections
    // and hands the human's two over ([`crate::sukint`]). The original
    // rolls within the settlement's walk; the replica rolls the row
    // whole once it stands played.
    season.sukint = crate::sukint::settle(records, &day_row, &mut season.random);
    let mut played = Vec::new();
    let mut faced = Vec::new();
    let mut controls = Vec::new();
    let mut cups = Vec::new();
    let mut reports = Vec::new();
    for slot in 0..world::SLOTS {
        let Some(nation) = world.country(slot).map(|country| country.nation) else {
            continue;
        };
        if !records.globals.played(i16::try_from(nation).unwrap_or(0)) {
            continue;
        }
        let walked = |family: u32| {
            cup_spans.iter().find(|(cup, _)| *cup == (nation, family)).map_or(&[][..], |(_, at)| &day_row[at.clone()])
        };
        faced.extend(cup_day(records, data, nation, day, walked(CUP_CODE), &mut season.random, &mut cups, &mut reports));
        supercup_day(records, data, nation, day, walked(SUPERCUP_CODE), &mut season.random);
        supercup_round_marks(records, data, nation, day, &mut season.random);
        league_cup_day(records, data, nation, day, walked(LEAGUE_CUP_CODE), &mut season.random);
        for level in 0..records.countries.leagues(usize::from(nation)) {
            let level = level as u8;
            let Some(row) = calendar.row(nation, usize::from(level)) else {
                continue;
            };
            let Some(matchday) = calendar.matchday(row, day) else {
                continue;
            };
            let due = League::of(records, nation, level).is_some_and(|league| {
                league.played() + 1 == matchday && !league.open_games().is_empty()
            });
            if due {
                let walked = spans.iter().find(|(league, _)| *league == (nation, level)).map(|(_, at)| &day_row[at.clone()]);
                faced.extend(settle(records, nation, level, (day, calendar), data, walked, &mut season.random, &mut controls, &mut reports));
                played.push((nation, level));
            }
        }
    }
    // The relegation days' games the list holds besides the leagues'
    // (`FUN_0062a325`'s 0x10000000, [`crate::promotion::play_day`]).
    let relegation = crate::promotion::play_day(records, calendar, day, &mut season.random);
    // Whether the day's list held any match (`FUN_0062a325`'s count):
    // a European or world day's row 0 lists its own, else the leagues
    // due, the cups' ties ([`cup_ties_listed`]) and the relegation's
    // games. A cup's replay day with no replay due lists nothing.
    let held = calendar.entry(0, day) & LISTING_KIND != 0
        || !listed.is_empty()
        || !day_row.is_empty()
        || relegation
        || listing_order(records).into_iter().any(|(country, level)| level == 0 && cup_ties_listed(records, calendar, country, day) > 0);
    // The European cups' games of a European day on the first row
    // (`FUN_0062a325`'s 0x50000000, [`crate::europe_day::play_day`]),
    // walked and played in their own row.
    let listed_before = sides.len();
    posted.extend(crate::europe_day::play_day(records, data, day, &mut sides, &mut notices, &mut season.random));
    let european = crate::europe_day::european(calendar.entry(0, day)) && sides.len() > listed_before;
    // The leagues' reports of the humans' matches, in the day's order,
    // once every match of the day is settled (`FUN_00550f29`).
    for played in &reports {
        report::write(records, played, &mut season.random);
    }
    // The day's Elf des Tages of each league played on its men, and the
    // first leagues' into the Elf des Jahres (`FUN_005dd992`).
    crate::day_eleven::day_end(records, &played, &mut season.random);
    // The leagues' clubs' tables and their countries' referees' day
    // (`FUN_0072530e`).
    crate::day_tables::day_end(records, &data.rules.league, &played, &mut season.random);
    // A day with a league match: the countries' best lists of their men
    // (`FUN_005db6c0`, no draw; a seam) and the men of the countries not
    // played their day ([`crate::abroad_day`], `FUN_0041108a`).
    if !played.is_empty() {
        crate::abroad_day::day_end(records, &mut season.random);
    }
    // A day with a national or league cup match: the top scorers' cup
    // goals (`FUN_005db9a3`).
    let cup_played = cup_spans.iter().any(|&((_, family), ref at)| matches!(family, CUP_CODE | LEAGUE_CUP_CODE) && !at.is_empty());
    if cup_played {
        crate::player_rankings::cup_goals(records);
    }
    crate::training_day::refresh_individual(records, &mut season.clubs, world);
    // The amateur clubs the day loaded go back to their records.
    crate::amateur_club::release(records);
    let reported = faced.iter().map(|f| f.club).collect();
    let walked = reports.iter().filter(|p| p.counts.is_some()).map(|p| p.sides).collect();
    let ranked = !played.is_empty() || cup_played || european;
    MatchDay { leagues: played, reported, faced, controls, cups, posted, notices, walked, sides, listed: held, ranked, logs }
}

/// The day's listed league matches in one row ([`walk_row`]), walked
/// and played ([`play_row`]): the watched day (`FUN_006f38b0`'s
/// `FUN_006f352e(count, row, 1)`), so the human's marked match plays its
/// minutes with the rest, unless dialog 0x74 picks its mode 0x1a, which
/// plays it after the row, or 0x21, which waits; then the humans' nerves
/// ([`crate::career::nerves_after_walk`]).
/// The row, the leagues' spans in it, what the walk told the human
/// clubs and the meetings' report lines, one per meeting. The walk's
/// lessons wait: the settlement's scorers, assists and saving keepers
/// teach theirs.
/// `drawn` are the nations' matches the day's list drew, a tournament's
/// group day's ([`list_day_row`]); a qualifiers' day lists its own here.
pub(crate) fn walk_day(
    records: &mut Records,
    data: &crate::data::Data,
    day: usize,
    listed: &[Listed],
    drawn: Vec<sim::Match>,
    random: &mut Random,
) -> (Vec<sim::Match>, Spans, CupSpans, Vec<crate::event_text::Posted>, Vec<u16>) {
    let (mut row, spans, cups) = walk_row(records, &data.calendar, day, listed, false);
    let mut posted = Vec::new();
    let mut notices = Vec::new();
    // A qualifiers' day's row holds the nations' matches alone
    // (`FUN_0067d891`): the walk's first loops mark and number them and
    // reckon each gate at the home nation's ground, the fourth lines the
    // computer's nations up, the kick-off reads each national side's club
    // object and the sixth enters their men (`FUN_00658cfb` over the
    // blocks) with the half's added time, and the celebrity tips; then
    // the row plays its minutes as the clubs' rows do (`FUN_006f352e`).
    // The minutes' fouls and books still find no national club object.
    // A tournament's group day walks the row its list drew the same way
    // (`FUN_00710839` on the buffer `FUN_0067dde0` filled).
    let nations = if drawn.is_empty() { crate::internationals::qualifiers_row(records, &data.calendar, day) } else { drawn };
    if row.is_empty() && !nations.is_empty() {
        row = nations;
        sim::pre_match(&mut row, Some(records), random);
        sim::crowd_row(&mut row, records, data, random);
        for m in &row {
            for which in 0..2 {
                crate::national::line_up_for_match(records, data, m.ids[which * 2] as i16, m.kind, m.nat_bits != 0);
            }
        }
        sim::kick_off_nations(&mut row, records, data, random);
        posted = sim::ready_row(&mut row, records, data, random);
        records.celebrity_tip = sim::celebrity_tip(&row, records, random);
        sim::play_matches(&mut row, true, Some(records), None, Some(data), random);
        // The matchday's end (`FUN_007108d3`, `FUN_0067dd06` a qualifier,
        // `FUN_0067e911` a tournament's match): the score in its group's
        // table or its knockout tie, then both nations' bans and caps.
        for m in &row {
            if m.kind & 0x7f08_0000 == crate::internationals::KNOCKOUT {
                crate::national::book_knockout(records, m);
            } else {
                crate::national::book_group_result(records, m.kind, m.ids[0] as u8, m.ids[2] as u8, m.goals);
            }
            for which in 0..2 {
                crate::national::book_qualifier(records, m.ids[which * 2] as u8, m.kind, &m.sides[which].red_kinds);
            }
            // The final's tie closes the tournament (`FUN_0067e911` →
            // `FUN_0067d2ac`/`FUN_0067d3c3`).
            if m.kind & 0x7f08_0000 == crate::internationals::KNOCKOUT && m.kind & 0x3f == crate::national::FINAL_TIE {
                crate::national::close_final(records, random);
            }
        }
        return (row, spans, cups, posted, notices);
    }
    if !row.is_empty() {
        posted = sim::pre_match_walk(&mut row, records, data, random);
        // The kick-off loop asks each side's club object its team
        // meeting (`FUN_006ef262`'s `FUN_005141c9`) before the minutes;
        // each meeting draws its report line for the alert 380.
        for k in 0..row.len() {
            for which in 0..2 {
                if let notice @ 1.. = crate::team_meeting::take_effect(records, data, day, &mut row[k], which, random) {
                    notices.push(notice);
                }
            }
        }
        play_row(&mut row, records, data, random);
        crate::career::nerves_after_walk(records, &row, random);
    }
    (row, spans, cups, posted, notices)
}

/// The row's minutes, `FUN_006f38b0`: the whole row walks together, the
/// marked matches with it, unless the display hands those to the 3D
/// engine ([`crate::live::simulated`]) — then the row walks without them
/// (`FUN_006f352e`'s third parameter nought) and each marked match plays
/// after it, the engine's set-up drawn first ([`crate::engine_setup`]).
/// Its minutes are the pump's case-2 body, not the walk's
/// ([`sim::walk_engine_minutes`]): the 3D engine's own simulation
/// talking to dialog 0xd4 stays unported, so the pump asks its coach
/// per minute and the human's result still books at the row's close,
/// which waits for these matches: the campaign's day 49 draws the
/// set-up and twelve pumped minutes before any grade.
fn play_row(row: &mut [sim::Match], records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    if !crate::live::simulated(records, row) {
        sim::play_matches(row, true, Some(records), None, Some(data), random);
        return;
    }
    let kicked: Vec<sim::Match> = row.to_vec();
    let walked = sim::walk_minutes(row, false, Some(records), Some(data), random);
    let mut alone: Vec<(usize, [sim::Match; 1], sim::Walk)> = Vec::new();
    for k in (0..row.len()).filter(|&k| row[k].nat_bits != 0) {
        crate::engine_setup::set_up(random);
        let mut one = [kicked[k]];
        let walk = sim::walk_engine_minutes(&mut one, Some(records), Some(data), random);
        alone.push((k, one, walk));
    }
    for k in 0..row.len() {
        match alone.iter_mut().find(|(at, ..)| *at == k) {
            Some((_, one, walk)) => sim::close_one(&mut one[0], true, walk.minute, records, None, Some(data), random),
            None => sim::close_one(&mut row[k], false, walked.minute, records, None, Some(data), random),
        }
    }
    for (k, one, walk) in alone {
        walk.stand_back(records);
        row[k] = one[0];
    }
    walked.stand_back(records);
}

/// A calendar entry's competition, its top bits (`& 0x7f000000`); none
/// on row 0 lets the leagues list their matchdays.
const LISTING_KIND: u32 = 0x7f00_0000;
/// A league matchday's entry runs below this (`FUN_0062a325`'s `< 0x3c`).
const LISTING_MATCHDAYS: u32 = 0x3c;
/// The groups of a split league's second phase each list four pairs
/// (`FUN_00690a9e`'s `FUN_0078a810(4)`).
const SPLIT_PAIRS: u32 = 4;

/// The draws of the day's match list (`FUN_0062a325` into the buffer at
/// `0x1baf714`): with no international or European kind on row 0 of the
/// calendar, the main country's leagues by level (`DAT_00b5cbb0`, its
/// `0xae60c4` count), then each further country's first league
/// (`DAT_00b5cbb4`, `DAT_00b5cbae` of them), each whose entry for the
/// day is a league matchday (1 to 0x3b) lists its pairs and marks one of
/// them for the doping control (`FUN_00692045` copying the league, no
/// draw; `FUN_00690a9e`, [`listing_picks`]). The cups' kinds list their
/// ties without these: the relegation's (0x10000000, `FUN_006d73a3`,
/// played by [`crate::promotion::play_day`]) draws as well, not here
/// yet; row 0's tournament (0x02000000) draws its grounds
/// ([`crate::internationals::tournament_row`]).
/// The picks, league by league.
pub fn list_day(records: &Records, calendar: &Calendar, day: usize, random: &mut Random) -> Vec<Listed> {
    list_day_row(records, calendar, day, random).0
}

/// The day's list as the game keeps it, and the save with it (block
/// `0x1baf6f0`: the count at `DAT_01baf710`, the 0x498-byte records from
/// `DAT_01baf714`). Every listing empties the buffer first
/// (`FUN_0062a325`'s `memset` of 0x2df00 bytes) and its count is what it
/// listed, so a day without matches leaves it empty — the week's poll of
/// its last day (`FUN_006da3a9`'s case 2) as much as each day's two
/// listings (its case 3), the poll's list being what a save at the turn
/// holds and the black cash box's teams to incite come from. A listed
/// record holds its sides, the side's league for a league's pairs
/// (+0x01/+0x05, `FUN_0063e2df`), the round, the ground and the doping
/// mark; the walk's figures of a played match are not kept here.
pub fn store_list(records: &mut Records, row: &[sim::Match]) {
    const LIST: &str = "0x1baf6f0";
    const RECORDS_AT: usize = 4;
    let levels: Vec<[u8; 2]> = row
        .iter()
        .map(|m| {
            let level = |k: usize| crate::betting::level_of(records, (m.ids[2 * k], m.ids[2 * k + 1]));
            if m.kind & LISTING_KIND == 0 { [level(0), level(1)] } else { [0, 0] }
        })
        .collect();
    let Some(b) = records.block_mut(LIST) else { return };
    b.fill(0);
    let room = b.len().saturating_sub(RECORDS_AT) / sim::RECORD;
    let mut count = 0u32;
    for (m, [home, away]) in row.iter().zip(levels).take(room) {
        let at = RECORDS_AT + count as usize * sim::RECORD;
        let mut r = m.record();
        (r[1], r[5]) = (home, away);
        b[at..at + sim::RECORD].copy_from_slice(&r);
        count += 1;
    }
    b[..RECORDS_AT].copy_from_slice(&count.to_le_bytes());
}

/// [`list_day`] with the nations' matches its row 0 drew: a tournament's
/// group day lists them with the grounds it draws (`FUN_0067dde0`), and
/// those the matchday plays ([`play_day`]); any other day lists none.
pub fn list_day_row(records: &Records, calendar: &Calendar, day: usize, random: &mut Random) -> (Vec<Listed>, Vec<sim::Match>) {
    let mut picks = Vec::new();
    if calendar.entry(0, day) & LISTING_KIND != 0 {
        let mut nations = Vec::new();
        if calendar.entry(0, day) & LISTING_KIND == crate::internationals::TOURNAMENT {
            nations = crate::internationals::tournament_row(records, calendar, day, random);
        }
        return (picks, nations);
    }
    for (country, level) in listing_order(records) {
        let Some(row) = calendar.row(country, usize::from(level)) else { continue };
        let entry = calendar.entry(row, day);
        if entry == 0 || entry >= LISTING_MATCHDAYS {
            continue;
        }
        if let Some(league) = League::of(records, country, level) {
            picks.push(((country, level), listing_picks(&league, entry as usize, random)));
        }
    }
    (picks, Vec::new())
}

/// What the day's list does to the leagues it takes besides their picks
/// ([`list_day_row`]): each clears its matchday's first scorer
/// (`FUN_00691983`), whether or not a pair stays open. The week's start
/// lists the day six on, and the day lists itself before its matches.
pub fn clear_first_scorers(records: &mut Records, calendar: &Calendar, day: usize) {
    if calendar.entry(0, day) & LISTING_KIND != 0 {
        return;
    }
    for (country, level) in listing_order(records) {
        let Some(row) = calendar.row(country, usize::from(level)) else { continue };
        let entry = calendar.entry(row, day);
        if entry != 0 && entry < LISTING_MATCHDAYS {
            crate::league_records::clear_first_scorer(records, (country, level));
        }
    }
}

/// The leagues the day's list walks (`FUN_0062a325`): the main country's
/// by level (`DAT_00b5cbb0`, its `0xae60c4` count), then each further
/// country's first (`DAT_00b5cbb4`, `DAT_00b5cbae` of them).
fn listing_order(records: &Records) -> Vec<(u16, u8)> {
    let globals = &records.globals;
    let main = u16::try_from(globals.main_country()).unwrap_or(0);
    let countries = globals.more_countries();
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(countries.len());
    let mains = (0..records.countries.leagues(usize::from(main)).max(0)).map(|level| (main, level as u8));
    let firsts = countries[..more].iter().map(|&c| (u16::try_from(c).unwrap_or(0), 0));
    mains.chain(firsts).collect()
}

/// A league on the day's match list, by country and level, and the pairs
/// its doping control takes ([`listing_picks`]).
pub type Listed = ((u16, u8), Vec<u32>);

/// The leagues' spans in the day's row, by country and level.
type Spans = Vec<((u16, u8), std::ops::Range<usize>)>;

/// The cups' spans in the day's row, by country and the cup's family
/// (the national cup's 0x40000000, England's league cup's 0x01000000).
type CupSpans = Vec<((u16, u32), std::ops::Range<usize>)>;

/// The stage a cup tie's listing lays at the match's +0x26, by its round
/// (`DAT_008a6140`): the third round already the quarter-finals' 4 of the
/// European stages, the final 7.
const CUP_STAGES: [i16; 7] = [0, 1, 2, 4, 5, 6, 7];
const CUP_FINAL_STAGE: i16 = 7;
/// The bits of a cup day's code its games keep (`FUN_006d0c6b`'s mask):
/// the second game, the league cup's family, the replay, the first game
/// a replay may follow and the game that decides.
const CUP_LISTED: u32 = 0xc138_0000;
/// The cup object's first round (+0x26, a word) and its country (+0x20).
const CUP_FIRST_ROUND: usize = 0x26 - 0x20;

/// A cup's ties of the day as `FUN_006cdfe0` (a national cup's day,
/// 0x40000000) or `FUN_006ceef0` (England's league cup's, 0x01000000) →
/// `FUN_006d0c6b` lists them into the row, for a country whose first row
/// holds such a day and a round from the cup's first on, with the cup's
/// family: each pairing
/// of the round (its first and count by the cup's mode, `DAT_008a5e10`)
/// — a replay's (0x80200000) only those not decided — its sides laid
/// home first by the code (`FUN_006cc1c6`: a second game the pairing's
/// second side at home, the first game's goals carried at +0x08/+0x09),
/// its kind the code's [`CUP_LISTED`] bits with the country's slot
/// times 0x100 and the pairing's number, its stage by the round
/// ([`CUP_STAGES`]) and its ground the home side's — a round of one
/// pairing whose first game decides is the final on the neutral ground
/// ([`crate::year::cup_final_ground`]), stage 7. Nothing is drawn. The
/// replica passes a pairing not drawn by, and one whose game a save set
/// back before the day already holds played. A supercup day of that row
/// lays its one tie instead ([`supercup_listing`]).
fn cup_listing(records: &Records, calendar: &Calendar, country: u16, day: usize) -> Option<(u32, Vec<sim::Match>)> {
    let code = calendar.entry(calendar.row(country, 0)?, day);
    let family = code & LISTING_KIND;
    if family == SUPERCUP_CODE {
        let ties = supercup_listing(records, calendar, country, day).into_iter().collect();
        return Some((SUPERCUP_CODE, ties));
    }
    let block = match family {
        CUP_CODE => format!("{CUPS_AT:#x}[{}]", records.countries.slot(usize::from(country))),
        LEAGUE_CUP_CODE => crate::cup_draw::LEAGUE_CUP.to_string(),
        _ => return None,
    };
    let cup = records.block(&block)?;
    let round = (code & 0x3f) as usize;
    let word = |at: usize| cup.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    let mut row = Vec::new();
    if (round as i16) < word(CUP_FIRST_ROUND) {
        return Some((family, row));
    }
    let mode = usize::try_from(word(0x24 - 0x20)).unwrap_or(0);
    let Some((start, count)) = cup_pairings(mode, round) else { return Some((family, row)) };
    let slot = records.countries.slot(usize::from(cup.first().copied().unwrap_or(0)));
    let kind = (code & CUP_LISTED) + u32::from(slot) * 0x100;
    let neutral = count == 1 && code & (CUP_SECOND | CUP_DECIDES) == CUP_DECIDES;
    let turned = code & CUP_SECOND != 0;
    for q in start..start + count {
        let Some(p) = cup.get(PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING) else { continue };
        if code & (CUP_SECOND | CUP_REPLAY) == CUP_SECOND | CUP_REPLAY && p[0xc] & CUP_PLAYED != 0 {
            continue;
        }
        // The replica's guards: a pairing not drawn, and one whose game of
        // the day a save already holds played (set back before its day).
        let played = if turned { CUP_SECOND_PLAYED } else { CUP_RESULT };
        if p[0] == 0 || p[4] == 0 || code & CUP_REPLAY == 0 && p[0xc] & played != 0 {
            continue;
        }
        let side = |at: usize| (p[at], u16::from_le_bytes([p[at + 2], p[at + 3]]));
        let (home, away) = if turned { (side(4), side(0)) } else { (side(0), side(4)) };
        let mut m = sim::Match::default();
        m.ids = [u16::from(home.0), home.1, u16::from(away.0), away.1];
        if turned {
            m.leg = [p[8], p[9]];
        }
        m.kind = kind + q as u32;
        m.stage = CUP_STAGES.get(round).copied().unwrap_or(0);
        (m.home_nation, m.home_id) = (home.0, home.1);
        if neutral {
            m.stage = CUP_FINAL_STAGE;
            let (nation, number) = crate::year::cup_final_ground(records, cup.first().copied().unwrap_or(0));
            (m.home_nation, m.home_id) = (nation, number as u16);
        }
        row.push(m);
    }
    Some((family, row))
}

/// The national cup's ties laid on the day's row, in the row's order and
/// with their listing kinds — the way `FUN_006e37b4` reads the laid row's
/// codes: an international day lays none, and only the national cup's
/// family (0x40000000) is kept. A tie's kind holds its pairing's place in
/// its low bits and the cup's slot in the bits above ([`cup_listing`]).
pub fn cup_kinds(records: &Records, calendar: &Calendar, day: usize) -> Vec<u32> {
    if calendar.entry(0, day) & LISTING_KIND != 0 {
        return Vec::new();
    }
    let mut kinds = Vec::new();
    for (country, level) in listing_order(records) {
        if level == 0
            && let Some((family, ties)) = cup_listing(records, calendar, country, day)
            && family == CUP_CODE
        {
            kinds.extend(ties.iter().map(|m| m.kind));
        }
    }
    kinds
}

/// How many ties a country's cup puts on the day's list
/// (`FUN_006d0c6b`'s count): every pairing of the round, from the cup's
/// first round on, drawn or not and whatever a save set back holds
/// played — on a replay's day (0x80200000) those not decided alone.
fn cup_ties_listed(records: &Records, calendar: &Calendar, country: u16, day: usize) -> usize {
    let Some(row) = calendar.row(country, 0) else { return 0 };
    let code = calendar.entry(row, day);
    let block = match code & LISTING_KIND {
        CUP_CODE => format!("{CUPS_AT:#x}[{}]", records.countries.slot(usize::from(country))),
        LEAGUE_CUP_CODE => crate::cup_draw::LEAGUE_CUP.to_string(),
        _ => return 0,
    };
    let Some(cup) = records.block(&block) else { return 0 };
    let round = (code & 0x3f) as usize;
    let word = |at: usize| cup.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    if (round as i16) < word(CUP_FIRST_ROUND) {
        return 0;
    }
    let mode = usize::try_from(word(0x24 - 0x20)).unwrap_or(0);
    let Some((start, count)) = cup_pairings(mode, round) else { return 0 };
    let replay = code & (CUP_SECOND | CUP_REPLAY) == CUP_SECOND | CUP_REPLAY;
    (start..start + count)
        .filter(|&q| !replay || cup.get(PAIRINGS + q * PAIRING + 0xc).is_some_and(|f| f & CUP_PLAYED == 0))
        .count()
}

/// The row the day's listing lays out ([`walk_row`]), as the week's start
/// reads it for the betting shop's offer of the day six on
/// ([`crate::betting::make_offer`]): each league's pairs of the
/// calendar's matchday, though a midweek round still lies between —
/// on day 301 the German and French leagues' 32nd of day 307, their
/// 31st not played until day 304.
pub fn listed_row(records: &Records, calendar: &Calendar, day: usize, listed: &[Listed]) -> Vec<sim::Match> {
    walk_row(records, calendar, day, listed, true).0
}

/// The day's row as the listing fills it (`FUN_00692045`'s
/// `FUN_00690a9e` into the buffer at `0x1baf714`): each listed league
/// due today puts its open pairs in its schedule's order, both sides'
/// country bytes and ids (+0x00..+0x06), the ground the home side's
/// (+0x28, the record's first dword copied), the kind its round counted
/// from nought (+0x20: the matchday less one, past a split league's
/// regular rounds the round of its second phase, `FUN_0068fd44`) and the
/// doping control's mark on the pair the list drew (+0x460, one in each
/// group of four in a split league's second phase). The original's
/// bytes +0x01/+0x05 (`FUN_0063e2df`) are left nought, as the walk's
/// trace reads its ids. A country whose first row holds a national cup's
/// day lists the cup's ties there instead ([`cup_listing`]).
/// The replica plays a league's matchday only where it comes next (a
/// save set back holds it played); `ahead`, listing a day to come, takes
/// the calendar's matchday as the original's listing does.
fn walk_row(records: &Records, calendar: &Calendar, day: usize, listed: &[Listed], ahead: bool) -> (Vec<sim::Match>, Spans, CupSpans) {
    let mut row = Vec::new();
    let mut spans = Vec::new();
    let mut cups = Vec::new();
    if calendar.entry(0, day) & LISTING_KIND != 0 {
        return (row, spans, cups);
    }
    for (country, level) in listing_order(records) {
        if level == 0
            && let Some((family, ties)) = cup_listing(records, calendar, country, day)
        {
            let start = row.len();
            row.extend(ties);
            cups.push(((country, family), start..row.len()));
            continue;
        }
        let Some(picks) = listed.iter().find(|(league, _)| *league == (country, level)).map(|(_, picks)| picks) else { continue };
        let Some(at) = calendar.row(country, usize::from(level)) else { continue };
        let Some(matchday) = calendar.matchday(at, day) else { continue };
        let Some(league) = League::of(records, country, level) else { continue };
        let games = if ahead { league.games_of(matchday - 1) } else { league.open_games() };
        if !ahead && league.played() + 1 != matchday || games.is_empty() {
            continue;
        }
        let regular = league.regular_matchdays();
        let round = if league.split() != 0 && matchday > regular { matchday - regular } else { matchday };
        let marked: Vec<usize> =
            picks.iter().enumerate().map(|(group, &pick)| group * SPLIT_PAIRS as usize + pick as usize).collect();
        let start = row.len();
        for (k, &(home, away, _)) in games.iter().enumerate() {
            let mut m = sim::Match::default();
            m.ids = [country, league.team(home) as u16, country, league.team(away) as u16];
            m.home_nation = country as u8;
            m.home_id = m.ids[1];
            m.kind = u32::try_from(round.saturating_sub(1)).unwrap_or(0);
            m.doping = marked.contains(&k);
            row.push(m);
        }
        spans.push(((country, level), start..row.len()));
    }
    (row, spans, cups)
}

/// The leagues the day's walk plays in its row ([`walk_row`]), which the
/// match screen keeps a table of each (`FUN_006fa2d1`: the main country's
/// leagues and the bonus lands' first whose bit `DAT_01bad04a` holds).
pub fn walked_leagues(records: &Records, calendar: &Calendar, day: usize, listed: &[Listed]) -> Vec<(u16, u8)> {
    walk_row(records, calendar, day, listed, false).1.into_iter().map(|(league, _)| league).collect()
}

/// The pair of a league's matchday the doping control takes
/// (`FUN_00690a9e`, the list's +0x460): one of its `teams / 2`; past the
/// regular rounds of a league split in two (G+0x1c; `FUN_0068fd13`'s
/// `teams * 2 - 2`, or `* 4 - 4` with four rounds at G+0x1a) one of four
/// in each group.
fn listing_picks(league: &League, matchday: usize, random: &mut Random) -> Vec<u32> {
    if league.split() == 0 || matchday <= league.regular_matchdays() {
        vec![random.below(u32::try_from(league.teams() / 2).unwrap_or(0))]
    } else {
        vec![random.below(SPLIT_PAIRS), random.below(SPLIT_PAIRS)]
    }
}

/// What a day's matches leave for the dialogs behind them: the leagues
/// that played, by country and level, and of each match a human's club
/// played, that club (`FUN_00551818`: the home side where it is a
/// human's, else the away side), in the order of the day's matches, and
/// the match itself; and the doping controls of the human clubs, for
/// dialog 41 each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchDay {
    pub leagues: Vec<(u16, u8)>,
    pub reported: Vec<(u8, i16)>,
    pub faced: Vec<Faced>,
    pub controls: Vec<crate::doping_control::Control>,
    /// The humans' national cup ties, as the interview reads them.
    pub cups: Vec<crate::interview::Fixture>,
    /// What the pre-match walk told the human clubs (a bench-warmer's
    /// complaint, [`sim::ready_row`]).
    pub posted: Vec<crate::event_text::Posted>,
    /// The team meetings' report lines the kick-off loop drew, one per
    /// meeting, for the alert 380 behind the day's walk
    /// (`FUN_005141c9`'s tail, [`crate::team_meeting::take_effect`]).
    pub notices: Vec<u16>,
    /// The humans' matches the engine walked, by their sides, home
    /// first: their reports hold the engine's record, which the
    /// interview's facts read ([`crate::interview::Fixture::engine`]).
    pub walked: Vec<[(u8, i16); 2]>,
    /// The day's list in its order, both sides of each match home first
    /// (the 0x498-byte records' +0/+2 and +4/+6 that the matchday's end
    /// walks, `FUN_007108d3` → `FUN_0062c74b`): the leagues' and cups'
    /// row, or the nations', then the European one.
    pub sides: Vec<[(u8, i16); 2]>,
    /// Whether the day's list held any match (`FUN_0062a325`): only then
    /// does the matchday's end run (`FUN_00710839` → `FUN_007108d3`),
    /// the national cups' draws among it (`FUN_0062eac3`).
    pub listed: bool,
    /// Whether the day settled a league match, a national or league cup
    /// tie or a European cup game (`FUN_007108d3`'s three flags), on
    /// which its end rebuilds the club ranking ([`crate::club_ranking`]).
    pub ranked: bool,
    /// The day's row as the walk left them, each with its league, for
    /// the match screen to replay ([`crate::live`]).
    pub logs: Vec<crate::live::Walked>,
}

/// A match a human's club played: the club its report is shown for, both
/// sides, home first, the crowd, and the visiting fans where the replica
/// draws them (the match record's +0x34 and +0x54, which the original
/// reckons before the match, `FUN_0078b26c` in `FUN_006ef296`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Faced {
    pub club: (u8, i16),
    pub sides: [(u8, i16); 2],
    pub attendance: i32,
    pub fans: Option<i32>,
    /// The half's score, home first (+0x12, +0x13).
    pub half: [u8; 2],
}

/// What a match of today is: a league's, on its matchday counted from 1,
/// or a national cup's tie, by its calendar code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixture {
    League { level: u8, matchday: usize },
    Cup { code: u32 },
}

/// The matches a human's club plays today, home side first, in the order
/// [`play_day`] plays them, before any is played: the national cup's ties
/// and the leagues' matchdays that are due (the day's match records the
/// original marks at +0x474 in `FUN_006ef296`, `FUN_00677428` over both
/// sides).
pub fn human_fixtures(records: &Records, world: &World, calendar: &Calendar, day: usize) -> Vec<([(u8, i16); 2], Fixture)> {
    let mut fixtures = Vec::new();
    for slot in 0..world::SLOTS {
        let Some(nation) = world.country(slot).map(|country| country.nation) else {
            continue;
        };
        if !records.globals.played(i16::try_from(nation).unwrap_or(0)) {
            continue;
        }
        let nat = u8::try_from(nation).unwrap_or(0);
        if let Some((code, ties)) = cup_ties(records, nation, calendar, day) {
            let turned = code & CUP_SECOND != 0;
            let u16_at = |p: &[u8], at: usize| u16::from_le_bytes([p[at], p[at + 1]]) as i16;
            for (_, p) in ties {
                let (h, a) = if turned { (4, 0) } else { (0, 4) };
                fixtures.push(([(p[h], u16_at(&p, h + 2)), (p[a], u16_at(&p, a + 2))], Fixture::Cup { code }));
            }
        }
        for level in 0..records.countries.leagues(usize::from(nation)) {
            let level = level as u8;
            let Some(row) = calendar.row(nation, usize::from(level)) else { continue };
            let Some(matchday) = calendar.matchday(row, day) else { continue };
            let Some(league) = League::of(records, nation, level) else { continue };
            if league.played() + 1 != matchday {
                continue;
            }
            for (home, away, _) in league.open_games() {
                fixtures.push(([(nat, league.team(home)), (nat, league.team(away))], Fixture::League { level, matchday }));
            }
        }
    }
    fixtures.retain(|&(sides, _)| report::human_side(records, sides).is_some());
    fixtures
}

/// The country's cup round of the day, if the day is one: its calendar
/// code and the ties still to play, by their pairing's index and bytes —
/// a first game finds its pairing open, a second leg or a replay its first
/// game played and nothing decided yet.
fn cup_ties(records: &Records, nation: u16, calendar: &Calendar, day: usize) -> Option<(u32, Vec<(usize, [u8; PAIRING])>)> {
    let row = calendar.row(nation, 0)?;
    let entry = calendar.entry(row, day);
    if entry & 0x7f00_0000 != CUP_CODE {
        return None;
    }
    let round = usize::try_from(entry & 0xffff).unwrap_or(0);
    let slot = records.countries.slot(usize::from(nation));
    let cup = records.block(&format!("{CUPS_AT:#x}[{slot}]"))?;
    let mode = usize::from(*cup.get(0x24 - 0x20)?).min(5);
    let (start, count) = cup_pairings(mode, round)?;
    let turned = entry & CUP_SECOND != 0;
    let ties = (start..start + count)
        .filter_map(|q| {
            let p = cup.get(PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING)?;
            let open = if turned {
                p[0xc] & CUP_RESULT != 0 && p[0xc] & (CUP_PLAYED | CUP_SECOND_PLAYED) == 0
            } else {
                p[0xc] & CUP_RESULT == 0
            };
            (p[0] != 0 && p[4] != 0 && open).then(|| Some((q, p.try_into().ok()?)))?
        })
        .collect();
    Some((entry, ties))
}

/// The game's switch for the table after the matchday (byte 0x08 of the
/// switches at `0xb5d13c`, `DAT_00b5d144`): 0 off, 1 the leagues with a
/// human's club, 2 all.
const TABLES_SWITCH: usize = 0x08;
const ALL_TABLES: u8 = 2;
/// The most leagues its list holds (`FUN_0072c650`, 0x16 at 0x1c2eff2).
pub const TABLES_MOST: usize = 22;

/// The leagues the table after the matchday shows, in its order
/// (`FUN_00729216`, at the matchday's end in `FUN_007108d3`): of the
/// leagues that played today, the main country's by their levels, then
/// each further country's first league — with the switch at 2 all of
/// them, else those a human's club plays in (`FUN_006774f5`); none with
/// it off, as the dialog then does not open (`FUN_00729370`, event 200).
pub fn tables_after(records: &Records, played: &[(u16, u8)]) -> Vec<(u16, u8)> {
    let switch = records.globals.game_options()[TABLES_SWITCH];
    if switch != 1 && switch != ALL_TABLES {
        return Vec::new();
    }
    let humans = statistics::human_clubs(records);
    let shown = |country: u16, level: u8| {
        played.contains(&(country, level))
            && (switch == ALL_TABLES
                || humans.iter().any(|&(c, club)| {
                    u16::from(c) == country
                        && u16::try_from(club)
                            .ok()
                            .and_then(|n| records.team(country, n))
                            .is_some_and(|t| t.level() == level)
                }))
    };
    let globals = &records.globals;
    let main = u16::try_from(globals.main_country()).unwrap_or(0);
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let leagues = records.countries.leagues(usize::from(main)).clamp(0, 0xff) as u8;
    let mains = (0..leagues).map(|level| (main, level));
    let countries = globals.more_countries();
    let firsts = countries[..more].iter().map(|&c| (u16::try_from(c).unwrap_or(0), 0));
    mains.chain(firsts).filter(|&(c, l)| shown(c, l)).take(TABLES_MOST).collect()
}

/// The cup's days sit on the country's first league row, coded 0x40 in the
/// top bits with the round in the low ones (`FUN_004cea5a`); Germany's row
/// names its six rounds at days 59, 115, 157, 234, 262 and 328. The round's
/// pairings stand where the mode's row of the table at 0x8a5e10 says, the
/// final one pairing behind the last of them.
const CUP_CODE: u32 = 0x4000_0000;
/// A pairing's flags: the result stands, the tie went to extra time (text
/// 0x761) or to penalties (text 0x762), whose score stays as it was.
const CUP_PLAYED: u8 = 0x08;
const CUP_RESULT: u8 = 0x20;
const CUP_EXTRA: u8 = 0x80;
const CUP_SHOOT: u8 = 0x40;
/// The second game of a tie stands played (`FUN_006cc255` sets 0x30).
const CUP_SECOND_PLAYED: u8 = 0x10;
/// A cup day's code: the second game of its tie, the venue turned — a
/// second leg, or with 0x200000 England's replay of a level first game;
/// a first game that decides (0x80000), or one a replay follows when it
/// ends level (0x100000). Spain's and Italy's rounds go over two legs,
/// Germany's are single games.
const CUP_SECOND: u32 = 0x8000_0000;
const CUP_REPLAY: u32 = 0x0020_0000;
const CUP_REPLAYABLE: u32 = 0x0010_0000;
const CUP_DECIDES: u32 = 0x0008_0000;
/// The cup's last round, its final: the sixth, whatever the mode, one
/// pairing behind the mode's last row. The original tests the same with
/// `FUN_006d12a8`, which asks the round against the rounds table's sixth.
const FINAL_ROUND: usize = 6;

/// The year calendar's entry of a fixture: kind 6, its code at +4, the
/// clubs at +8 and +0xc, the score at +0x10, the flags at +0x14 — 0x20
/// for a result that stands, 0x08 on a cup tie — and the hosting club
/// again at +0x16 (`FUN_0062a0ad`). The season's booking keeps every
/// cup day from the start, a not-yet-drawn round naming no club; when
/// a club leaves the cup its day's entry falls away (`FUN_0072ded2`).
const YEAR_MATCH: u8 = 6;
const YEAR_HOME: usize = 8;
const YEAR_AWAY: usize = 0xc;
const YEAR_GOALS: usize = 0x10;
const YEAR_FLAGS: usize = 0x14;
const YEAR_VENUE: usize = 0x16;
const YEAR_RESULT: u8 = 0x20;
const YEAR_CUP: u8 = 0x08;

/// One game of a knock-out tie (a relegation's — the cups' walk in the
/// engine, [`settle_tie`]), its
/// result into the tie as `FUN_006cc255` stores it: both sides' goals
/// and halves, the home side the tie's away one when `turned` (a second
/// game, `FUN_006cc1c6`); `how` the code's second game, England's
/// replay, a first game a replay may follow, and a game that decides.
/// The goals as played, home first, the halves, the tie's flags and the
/// winner (+0xd: 0 the tie's home side) where the game decides one.
pub(crate) fn score_tie(
    tie: &mut [u8; PAIRING],
    home: [i16; 4],
    away: [i16; 4],
    how: [bool; 4],
    random: &mut Random,
) -> (u8, u8, u8, u8, u8, Option<u8>) {
    let [turned, replay, replayable, decides] = how;

    let (mut hg, hh) = goals(home, away, HOME_EDGE, random);
    let (mut ag, ah) = goals(away, home, -HOME_EDGE, random);
    // The result as `FUN_006cc255` stores it, in the tie's own sides:
    // a first leg only stands, a game that decides names the winner —
    // two legs by their sum, then the away goals (`FUN_00677ed4`); a
    // game a replay may follow decides only when it is not level.
    let own = |hg: u8, ag: u8| if turned { (ag, hg) } else { (hg, ag) };
    let sum = |f: u8, s2: u8| {
        if turned && !replay {
            (u16::from(tie[8]) + u16::from(f), u16::from(tie[9]) + u16::from(s2))
        } else {
            (u16::from(f), u16::from(s2))
        }
    };
    let mut flags = CUP_RESULT;
    let mut winner = None;
    let (first, second) = own(hg, ag);
    if replayable && first != second {
        flags |= CUP_PLAYED;
        winner = Some(u8::from(first < second));
    } else if decides {
        flags |= CUP_PLAYED;
        let (ta, tb) = sum(first, second);
        let mut won = ta.cmp(&tb);
        if won == std::cmp::Ordering::Equal && turned && !replay {
            // The tie's away side scored its away goals in the first
            // leg, its home side in this one.
            won = u16::from(first).cmp(&u16::from(tie[9]));
        }
        if won == std::cmp::Ordering::Equal {
            flags |= CUP_EXTRA;
            let (et, _) = goals(home, away, 0, random);
            let (at, _) = goals(away, home, 0, random);
            hg = hg.saturating_add(et / 2 + u8::from(et % 2 != 0));
            ag = ag.saturating_add(at / 2 + u8::from(at % 2 != 0));
            let (f, s2) = own(hg, ag);
            let (ta, tb) = sum(f, s2);
            won = ta.cmp(&tb);
            if won == std::cmp::Ordering::Equal {
                flags |= CUP_SHOOT;
                let total = |s: &[i16; 4]| s.iter().map(|&v| i32::from(v)).sum::<i32>().max(1);
                let (hs, as_) = (total(&home), total(&away));
                let home_wins = i32::try_from(random.below((hs + as_) as u32)).unwrap_or(0) < hs;
                won = if home_wins != turned { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Less };
            }
        }
        winner = Some(u8::from(won == std::cmp::Ordering::Less));
    }
    let (first, second) = own(hg, ag);
    if turned {
        tie[0xa] = first;
        tie[0xb] = second;
        tie[0xc] |= flags | CUP_SECOND_PLAYED;
    } else {
        tie[8] = first;
        tie[9] = second;
        tie[0xc] = flags;
    }
    tie[0xd] = winner.unwrap_or(0);
    (hg, ag, hh, ah, flags, winner)
}

/// Play the country's cup round when the day is one: its ties the day's
/// list walked and played in the row (`walked`, [`cup_listing`]), each
/// settled in the row's order as the matchday's end does
/// ([`settle_walked_tie`]); the walk booked the gates on the cup takings
/// ([`crate::crowd::cup_gate`]).
/// The rest of the round's settlement (`FUN_006ce00e`) but the premiums
/// and the clubs' moves below waits. The round's last game played draws
/// the next and names the human's new tie on his calendar waits too,
/// for the matchday's very end ([`round_after_day`], called from
/// [`crate::cup_results::day`]). The human's year calendar keeps its
/// entries: the played round fills its score into the day's entry. The
/// human clubs' reports wait for the day's end in `reports`.
#[allow(clippy::too_many_arguments)]
fn cup_day(
    records: &mut Records,
    data: &crate::data::Data,
    nation: u16,
    day: usize,
    walked: &[sim::Match],
    random: &mut Random,
    cups: &mut Vec<crate::interview::Fixture>,
    reports: &mut Vec<report::Played>,
) -> Vec<Faced> {
    let calendar = &data.calendar;
    let Some((entry, _)) = cup_ties(records, nation, calendar, day) else {
        return Vec::new();
    };
    let round = usize::try_from(entry & 0xffff).unwrap_or(0);
    let slot = records.countries.slot(usize::from(nation));
    let name = format!("{CUPS_AT:#x}[{slot}]");
    let Some(mode) = records.block(&name).and_then(|cup| cup.get(0x24 - 0x20)).copied() else {
        return Vec::new();
    };
    let mode = usize::from(mode).min(5);
    let (Some((start, _)), Some(_)) = (cup_pairings(mode, round), calendar.row(nation, 0)) else {
        return Vec::new();
    };
    let u16_at = |p: &[u8], at: usize| u16::from_le_bytes([p[at], p[at + 1]]);
    let turned = entry & CUP_SECOND != 0;
    let replay = turned && entry & CUP_REPLAY != 0;
    let mut marks: Vec<(u8, u16, u8, u16, u8, u8)> = Vec::new();
    let mut through: Vec<(u8, u16)> = Vec::new();
    let mut beaten: Vec<(u8, u16)> = Vec::new();
    let mut reported = Vec::new();
    for m in walked {
        let Some((tie, scorers, referee)) = settle_walked_tie(records, data, day, &name, CUP_CODE, m, random) else { continue };
        let sides = [(m.ids[0] as u8, m.ids[1]), (m.ids[2] as u8, m.ids[3])];
        let named = [(sides[0].0, sides[0].1 as i16), (sides[1].0, sides[1].1 as i16)];
        let [hg, ag] = m.goals.map(|g| g as u8);
        if tie[0xc] & CUP_PLAYED != 0 {
            let at = usize::from(tie[0xd] != 0);
            through.push((tie[at * 4], u16_at(&tie, at * 4 + 2)));
            beaten.push((tie[(1 - at) * 4], u16_at(&tie, (1 - at) * 4 + 2)));
        }
        marks.push((sides[0].0, sides[0].1, sides[1].0, sides[1].1, hg, ag));
        // The match as its record keeps it for the report: a second leg
        // with the first's goals as the tie keeps them, the away side's
        // first (+0x08, +0x09), and the extra time and penalties.
        let leg = turned && !replay;
        if let Some(club) = report::human_side(records, named) {
            let played = report::Played {
                sides: named,
                goals: [hg, ag],
                half: m.half,
                kind: entry,
                flags: (m.flags & (CUP_EXTRA | CUP_SHOOT)) | if leg { CUP_SECOND_PLAYED } else { 0 },
                leg: if leg { m.leg } else { [0, 0] },
                attendance: m.crowd,
                gate: m.gate,
                scorers,
                stations: m.stations,
                referee,
                counts: Some(report::Counts::of(m)),
                tv: m.tv,
                tv_share: m.tv_share,
                record: Some(m.record()),
                best: m.best_man,
                goal_rows: Some(m.goal_rows[..usize::from(m.goal_rows_len)].to_vec()),
                events: m.events[..usize::from(m.events_len)].to_vec(),
            };
            cups.push(crate::interview::Fixture {
                sides: played.sides,
                goals: played.goals.map(i16::from),
                kind: played.kind,
                leg: played.leg.map(i16::from),
                engine: played.counts.is_some(),
            });
            reported.push(Faced { club, sides: played.sides, attendance: played.attendance, fans: Some(m.visitors), half: played.half });
            reports.push(played);
        }
    }
    // The final decided goes into the country's cup winners and its
    // winner's count of cups ([`crate::honours::cup_final`]).
    if round >= FINAL_ROUND {
        let tie = records
            .block(&name)
            .and_then(|b| b.get(PAIRINGS + start * PAIRING..PAIRINGS + start * PAIRING + crate::honours::FINAL_PAIRING))
            .map(<[u8]>::to_vec);
        if let Some(tie) = tie.filter(|t| t[0xc] & CUP_PLAYED != 0) {
            crate::honours::cup_final(records, nation, &tie);
        }
    }
    // Every club that came through its tie gets what the round pays: the
    // trainer's premium for reaching the round and the main sponsor's cup
    // extra (`FUN_006cebcd`), and beside it its human trainer's standing
    // with the board one up (`FUN_006cdb29`). The final won adds the
    // manager's premium for a title and the sponsor's second extra
    // (`FUN_006cec7f`, the round `FUN_006d12a8` names the cup's last).
    // The tie decided then moves both clubs (`FUN_006ce00e`): before the
    // final the winner up and the loser down, the final's winner alone
    // ([`crate::club_moves::tie`]). All of it only on a day whose code
    // says it decides (0x80000, `FUN_006ce00e` at 0x6ce27f): England's
    // first games, which a replay follows when level (0x100000), pay
    // nothing even to a club that wins outright; only the replays do.
    let mood = Some(&data.rules.discipline.mood);
    let decides = entry & CUP_DECIDES != 0;
    for ((country, number), (bc, bn)) in through.into_iter().zip(beaten).filter(|_| decides) {
        settlement::cup_premium(records, u16::from(country), number, round >= FINAL_ROUND);
        crate::standing::board(records, (country, number as i16), 1);
        if round >= FINAL_ROUND {
            crate::club_moves::tie(records, mood, (u16::from(country), number), crate::club_moves::FINAL_WON);
        } else {
            crate::club_moves::tie(records, mood, (u16::from(country), number), crate::club_moves::TIE_WON);
            crate::club_moves::tie(records, mood, (u16::from(bc), bn), crate::club_moves::TIE_LOST);
        }
        // The final counts both ways in the men who played it: its winner
        // the cup (kind 4), its loser the finalist's part (kind 0xd,
        // `FUN_006b50a4` at `FUN_006ce00e`'s last round, which
        // `FUN_006d12a8` names) — a kind the game marks nowhere, so it
        // only fills the career record's own counter.
        if round >= FINAL_ROUND {
            crate::honours::title(records, u16::from(country), number, crate::honours::CUP);
            crate::honours::title(records, u16::from(bc), bn, crate::honours::CUP_FINALIST);
        }
    }
    // On the human's year calendar the round's day fills its score, the
    // flags saying the result stands (0x20) and the tie a cup one (0x08).
    for (hc, hn, ac, an, hg, ag) in &marks {
        for (country, number) in [(*hc, *hn), (*ac, *an)] {
            let Some(slot) = human_slot(records, country, number) else {
                continue;
            };
            if let Some(cal) = records.calendars.get_mut(slot) {
                let mut e = cal.entry(day);
                if e[0] == YEAR_MATCH
                    && u32::from_le_bytes([e[4], e[5], e[6], e[7]]) & 0x7f00_0000 == CUP_CODE
                {
                    e[YEAR_GOALS] = *hg;
                    e[YEAR_GOALS + 1] = *ag;
                    e[YEAR_FLAGS] |= YEAR_RESULT | YEAR_CUP;
                    cal.set_entry(day, e);
                }
            }
        }
    }
    reported
}

/// The cup round played to its end draws its next at the matchday's very
/// end, once the day's reports, tables and abroad games are settled —
/// `FUN_0062eac3` runs there, after `FUN_00550f29`, `FUN_0072530e` and
/// `FUN_0041108a`, and [`crate::cup_results::day` standing in it calls
/// this. The national cup draws when its every drawn pairing stands
/// decided (`FUN_006d130a` → `FUN_006cdfb7` → `FUN_006d0ed0`), the
/// final's winner needing no drawing on; England's league cup draws on
/// the day its code notes the round deciding (`FUN_006ceedc`, the
/// 0x80000), the final's aside.
///
/// The next round's day on the country's first row then carries the
/// human's new tie — both clubs, the home one as venue again — while the
/// club gone from the cup sees its entry fall away to nothing. A round
/// over two legs has two days, the second's venue turned (a replay's day
/// stays as it is, the first game not yet played).
pub(crate) fn round_after_day(
    records: &mut Records,
    calendar: &Calendar,
    nation: u16,
    code: u32,
    random: &mut Random,
) {
    use crate::cup_draw::LEAGUE_CUP;
    let round = usize::try_from(code & 0x3f).unwrap_or(0);
    if code & 0x7f00_0000 == LEAGUE_CUP_CODE {
        if code & LEAGUE_CUP_DECIDES != 0 && round < FINAL_ROUND && records.block(LEAGUE_CUP).is_some() {
            crate::cup_draw::draw_next(records, LEAGUE_CUP, round, random);
        }
        return;
    }
    // The round is through when its every drawn pairing stands played;
    // the final's winner needs no drawing on.
    if round >= FINAL_ROUND {
        return;
    }
    let slot = records.countries.slot(usize::from(nation));
    let name = format!("{CUPS_AT:#x}[{slot}]");
    let Some(mode) = records.block(&name).and_then(|cup| cup.get(0x24 - 0x20)).copied() else {
        return;
    };
    let mode = usize::from(mode).min(5);
    let (Some((start, count)), Some(row)) = (cup_pairings(mode, round), calendar.row(nation, 0)) else {
        return;
    };
    let u16_at = |p: &[u8], at: usize| u16::from_le_bytes([p[at], p[at + 1]]);
    let mut winners: Vec<(u8, u16)> = Vec::new();
    let drawn = records.block(&name).is_some_and(|cup| {
        for q in start..start + count {
            let Some(p) = cup.get(PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING) else {
                continue;
            };
            if p[0] == 0 {
                continue;
            }
            if p[0xc] & CUP_PLAYED == 0 {
                return false;
            }
            let at = usize::from(p[0xd] != 0);
            winners.push((p[at * 4], u16_at(p, at * 4 + 2)));
        }
        true
    });
    let Some((next, pairs)) = drawn.then(|| cup_pairings(mode, round + 1)).flatten() else {
        return;
    };
    if winners.len() != 2 * pairs {
        return;
    }
    // The next round drawn as the original draws it (`FUN_006d0ed0`).
    crate::cup_draw::draw_next(records, &name, round, random);
    // The calendar slots of the round's every human club — both sides of
    // each drawn pairing, the club gone from the cup as much as the one
    // through — keep their next round's day.
    let mut slots: Vec<usize> = Vec::new();
    for q in start..start + count {
        let Some(p) = records
            .block(&name)
            .and_then(|cup| cup.get(PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING))
        else {
            continue;
        };
        if p[0] == 0 {
            continue;
        }
        for (country, number) in [(p[0], u16_at(p, 2)), (p[4], u16_at(p, 6))] {
            if let Some(held) = human_slot(records, country, number) {
                slots.push(held);
            }
        }
    }
    slots.sort();
    slots.dedup();
    let next_days: Vec<(usize, u32)> = (0..PLANNER_DAYS)
        .map(|d| (d, calendar.entry(row, d)))
        .filter(|&(_, entry)| entry & 0x7f00_0000 == CUP_CODE && entry & CUP_REPLAY == 0 && usize::try_from(entry & 0xffff).unwrap_or(0) == round + 1)
        .collect();
    if next_days.is_empty() {
        return;
    }
    let mut ties: Vec<(usize, (u8, u16, u8, u16))> = Vec::new();
    for j in 0..pairs {
        let Some(p) = records.block(&name).and_then(|cup| {
            cup.get(PAIRINGS + (next + j) * PAIRING..PAIRINGS + (next + j + 1) * PAIRING)
        }) else {
            continue;
        };
        if p[0] == 0 {
            continue;
        }
        let tie = (p[0], u16_at(p, 2), p[4], u16_at(p, 6));
        for (country, number) in [(tie.0, tie.1), (tie.2, tie.3)] {
            if let Some(held) = human_slot(records, country, number) {
                ties.push((held, tie));
            }
        }
    }
    for held in slots {
        let Some(cal) = records.calendars.get_mut(held) else {
            continue;
        };
        for &(next_day, entry) in &next_days {
            let Some((_, tie)) = ties.iter().find(|(s, _)| *s == held) else {
                cal.set_entry(next_day, [0; PLANNER_ENTRY]);
                continue;
            };
            let (hc, hn, ac, an) = if code & CUP_SECOND != 0 { (tie.2, tie.3, tie.0, tie.1) } else { *tie };
            let mut e = cal.entry(next_day);
            if e[0] != YEAR_MATCH {
                e = [0; PLANNER_ENTRY];
                e[0] = YEAR_MATCH;
                e[1] = 1;
                e[4..8].copy_from_slice(&entry.to_le_bytes());
            }
            e[YEAR_HOME] = hc;
            e[YEAR_HOME + 2..YEAR_HOME + 4].copy_from_slice(&hn.to_le_bytes());
            e[YEAR_AWAY] = ac;
            e[YEAR_AWAY + 2..YEAR_AWAY + 4].copy_from_slice(&an.to_le_bytes());
            e[YEAR_VENUE] = hc;
            e[YEAR_VENUE + 2..YEAR_VENUE + 4].copy_from_slice(&hn.to_le_bytes());
            e[YEAR_GOALS] = 0;
            e[YEAR_GOALS + 1] = 0;
            e[YEAR_FLAGS] = 0;
            cal.set_entry(next_day, e);
        }
    }
}

/// The calendar slot of a cup club's human manager, if it has one.
/// A supercup's days sit on the country's first league row, coded 0x30
/// with the round in the low bits: Germany's tournament plays its rounds
/// 0 to 3 and its final (4) on days 33 to 45, the others one final, Italy
/// and Spain over two legs — the second turned (the code's high bit) —,
/// the code's 0x80000 deciding the tie in that game.
const SUPERCUP_CODE: u32 = 0x3000_0000;
const SUPERCUP_DECIDES: u32 = 0x0008_0000;
const SUPERCUP_TURNED: u32 = 0x8000_0000;
const SUPERCUP_FINAL: usize = 4;
/// The countries' lists of finals (`DAT_00b19150` in the lists block, by
/// slot): twenty entries of the year and the final tie; the day of the
/// last one (`DAT_00b5df90`).
const FINALS_BLOCK: &str = "0xb0b6b8";
const FINALS_AT: usize = 0xb19150 - 0xb0b6b8;
const FINALS_PER_SLOT: usize = 0x140;
const FINAL_ENTRY: usize = 0x10;
const LAST_FINAL_DAY: usize = 0xb5df90;

/// The country's supercup tie of the day as `FUN_006cd30b` lays it into
/// the row: one game, its kind the day's code with the low byte given to
/// the round alone — the original masks it by `(short)round - 0x100`,
/// which clears the 0x40 and 0x80 a cup day's code carries — plus the
/// country's slot times 0x100, its stage 5 before the semi-finals, 6 at
/// those and 7 at the final, and its sides as `FUN_006cc1c6` hands them:
/// the tie's first side at home, a second leg turned with the first's
/// goals carried. The ground is that side's own, save where the game
/// decides on a neutral one, which the day's listing takes from the
/// country's slot always ([`crate::year::supercup_ground`]) — where the
/// fixture list sends a German tie's first four to the league cup's
/// grounds ([`crate::year::listed_ground`]). Nothing is drawn.
fn supercup_listing(records: &Records, calendar: &Calendar, country: u16, day: usize) -> Option<sim::Match> {
    use crate::supercup::{TIE, TIES};
    let code = calendar.entry(calendar.row(country, 0)?, day);
    let round = usize::try_from(code & 0x3f).unwrap_or(0);
    // A country whose supercup is one game or two legs names its final
    // round alone; Germany's tournament plays its rounds in order.
    if !crate::supercup::is_tournament(records, country) && round != SUPERCUP_FINAL {
        return None;
    }
    let slot = records.countries.slot(usize::from(country));
    let name = format!("{:#x}[{slot}]", crate::supercup::OBJECT);
    let at = TIES + round * TIE;
    let tie = records.block(&name)?.get(at..at + TIE)?;
    // The replica's guards: a tie not drawn, and the game of the day a
    // save already holds played; a second leg waits for the first's score.
    if tie[0] == 0 || tie[4] == 0 || (tie[0xc] & CUP_RESULT != 0) != (code & SUPERCUP_TURNED != 0) {
        return None;
    }
    let side = |at: usize| (tie[at], u16::from_le_bytes([tie[at + 2], tie[at + 3]]));
    let (home, away) = if code & SUPERCUP_TURNED == 0 { (side(0), side(4)) } else { (side(4), side(0)) };
    let mut m = sim::Match::default();
    m.ids = [u16::from(home.0), home.1, u16::from(away.0), away.1];
    m.kind = (code & !0xff) + u32::from(slot) * 0x100 + u32::try_from(round).unwrap_or(0);
    m.stage = if round < 2 { 5 } else if round < 4 { 6 } else { 7 };
    (m.home_nation, m.home_id) = (home.0, home.1);
    if code & SUPERCUP_TURNED != 0 {
        m.leg = [tie[8], tie[9]];
    }
    if m.kind & 0x8008_0000 == SUPERCUP_DECIDES {
        let (nation, number) = crate::year::supercup_ground(records, usize::from(slot));
        (m.home_nation, m.home_id) = (nation, number as u16);
    }
    Some(m)
}

/// Settle the country's supercup games of the day, the one tie its list
/// laid and the walk played (`walked`, [`supercup_listing`]), as the
/// matchday's end does it (`FUN_007108d3`'s branch for the code 0x30):
/// the result stored as `FUN_006cc255` stores a cup's, which the supercup
/// object calls at a pairing of its own ([`settle_tie`], alike but for its
/// place — the first leg's score at +8, the second's at +0xa, the flags
/// at +0xc (0x20 a score stands, 0x08 decided, 0x80 extra time, 0x40
/// penalties), the winner's side at +0xd, two legs by their sum and the
/// away goals). In a tournament the winner moves on (`FUN_006cd4cf`) by
/// the game's own goals: a level one, which penalties decided, takes the
/// tie's second side, as the original weighs the record's +0x0e against
/// its +0x10. From the first two ties the winner goes to the third and
/// fourth, against the first and second of the six; from those to the
/// final's home and away side. The final decided goes into the country's
/// list of finals and its winner's trainer counts the title, whose money
/// by the round waits unwritten (`FUN_006cc61b`); the human's year
/// calendar takes the score and his next tie.
/// The walk filled the crowd and wore the men, booking no penny on the
/// clubs ([`crate::presale::supercup_crowd`],
/// [`crate::crowd::supercup_gate`]). Of the cup's settlement this branch
/// has the stood men off the pitch, both clubs' runs, the crowd lists and
/// the travel — that once over the game, not guarded by the ground's
/// owner as the cup's is — and both clubs' next match noted: no month
/// points, no cup books for the men, no mark for the next match, no
/// drought's talks, no premium and no club moved. The engine's cards into
/// the league's counts (`FUN_00744173`) wait, and draw nothing.
fn supercup_day(records: &mut Records, data: &crate::data::Data, nation: u16, day: usize, walked: &[sim::Match], random: &mut Random) {
    use crate::supercup::{FINAL_TIE, SIX, TIE, TIES};
    if walked.is_empty() {
        return;
    }
    let calendar = &data.calendar;
    let Some(row) = calendar.row(nation, 0) else { return };
    if calendar.entry(row, day) & LISTING_KIND != SUPERCUP_CODE {
        return;
    }
    let tournament = crate::supercup::is_tournament(records, nation);
    let slot = records.countries.slot(usize::from(nation));
    let name = format!("{:#x}[{slot}]", crate::supercup::OBJECT);
    let u16_at = |p: &[u8], at: usize| u16::from_le_bytes([p[at], p[at + 1]]);
    for m in walked {
        let round = usize::try_from(m.kind & 0x3f).unwrap_or(0);
        let at = TIES + round * TIE;
        let Some(mut tie) = records
            .block(&name)
            .and_then(|b| b.get(at..at + TIE))
            .and_then(|t| <[u8; PAIRING]>::try_from(t).ok())
        else {
            continue;
        };
        settle_tie(&mut tie, m);
        if let Some(p) = records.block_mut(&name).and_then(|b| b.get_mut(at..at + TIE)) {
            p.copy_from_slice(&tie);
        }
        let sides = [(m.ids[0] as u8, m.ids[1]), (m.ids[2] as u8, m.ids[3])];
        let [hg, ag] = m.goals.map(|g| g as u8);
        for (which, &(country, number)) in sides.iter().enumerate() {
            let stood: Vec<u16> = sim::stood_men(m, which, records).into_iter().map(|(id, _)| id).collect();
            sim::sat_out_rest(records, (country, number), &stood);
            for &id in &stood {
                crate::training_day::leave_youth_round(records, (u16::from(country), number), id);
            }
        }
        book_tie_crowd(records, sides[0], sides[1], [hg, ag], m.crowd, SUPERCUP_CODE);
        crate::europe_day::team_runs(records, sides[0], hg, ag, false);
        crate::europe_day::team_runs(records, sides[1], ag, ag, false);
        // The store weighs the game's own goals, so a level one, which
        // penalties decided, moves the tie's second side on.
        let won = usize::from(hg <= ag) * 4;
        if let (true, Some(b)) = (tournament, records.block_mut(&name)) {
            match round {
                0 | 1 => {
                    let dest = TIES + (round + 2) * TIE;
                    let id = [tie[won + 2], tie[won + 3]];
                    let seed = [b[SIX + 2 * round], b[SIX + 2 * round + 1]];
                    let country = b[0];
                    b[dest] = country;
                    b[dest + 2..dest + 4].copy_from_slice(&id);
                    b[dest + 4] = country;
                    b[dest + 6..dest + 8].copy_from_slice(&seed);
                }
                2 | 3 => {
                    let side_at = FINAL_TIE + (round - 2) * 4;
                    let side: [u8; 4] = tie[won..won + 4].try_into().unwrap_or_default();
                    b[side_at..side_at + 4].copy_from_slice(&side);
                }
                _ => {}
            }
        }
        // The final decided: its winner's trainer counts the supercup in
        // his career (`FUN_006cc61b`: `FUN_006b50a4` with kind 5) and the
        // tie heads the country's list of finals, the oldest of twenty
        // dropped (`FUN_006ccc2a`, `FUN_006cd999`) — the original writes
        // that list off the code that decides, the replica once the tie
        // stands decided — and the day is noted.
        if round >= SUPERCUP_FINAL && tie[0xc] & CUP_PLAYED != 0 {
            let w = usize::from(tie[0xd] != 0) * 4;
            crate::honours::title(records, u16::from(tie[w]), u16_at(&tie, w + 2), crate::honours::SUPERCUP);
            let final_tie = records.block(&name).and_then(|b| b.get(FINAL_TIE..FINAL_TIE + FINAL_ENTRY - 2)).map(<[u8]>::to_vec);
            let year = records.globals.start_year();
            if let (Some(t), Some(b)) = (final_tie, records.block_mut(FINALS_BLOCK)) {
                let list_at = FINALS_AT + usize::from(slot) * FINALS_PER_SLOT;
                if let Some(list) = b.get_mut(list_at..list_at + FINALS_PER_SLOT) {
                    list.copy_within(FINAL_ENTRY.., 0);
                    let last = FINALS_PER_SLOT - FINAL_ENTRY;
                    list[last..last + 2].copy_from_slice(&year.to_le_bytes());
                    list[last + 2..].copy_from_slice(&t);
                }
            }
            records.globals.put::<u16>(LAST_FINAL_DAY, day as u16);
        }
        // The human's calendar: the day's score, and his supercup days anew.
        for (country, number) in sides {
            let Some(held) = human_slot(records, country, number) else { continue };
            if let Some(cal) = records.calendars.get_mut(held) {
                let mut e = cal.entry(day);
                if e[0] == YEAR_MATCH && u32::from_le_bytes([e[4], e[5], e[6], e[7]]) & LISTING_KIND == SUPERCUP_CODE {
                    e[YEAR_GOALS] = hg;
                    e[YEAR_GOALS + 1] = ag;
                    e[YEAR_FLAGS] |= YEAR_RESULT | YEAR_CUP;
                    cal.set_entry(day, e);
                }
            }
            crate::year::rebook_supercup(records, calendar, held, (u16::from(country), number), day + 1);
        }
        // The branch's last calls: the travel of the game, once and for
        // the visitor — the decompile lost which side `FUN_00622472` is
        // handed, and only the visitor's ground is not its own to ask —
        // and both clubs' next match noted.
        crate::europe_day::cup_travel(records, sides[1], (m.home_nation, m.home_id as i16));
        for &(country, number) in &sides {
            crate::year::note_next_match(records, data, u16::from(country), number, day, random);
        }
    }
}

/// The supercup day's round set-up (`FUN_0062eac3`'s branch for the code
/// 0x30, `FUN_006ccbca` → `FUN_006cd69a`), once the day's game is settled
/// and its winner has moved on: each club it reaches has its next match
/// noted, its men marked for it and, without a human trainer, its line-up
/// computed (`FUN_006cc3bf` → `FUN_00710893`). In the tournament rounds 0
/// and 1 reach their tie's two clubs and the seed the settlement put in
/// the away side of the semi-final its winner moved into; round 2 the
/// first semi-final's two, round 3 both semi-finals'; any other round, and
/// the only one of a country whose supercup is one game or two legs, the
/// final's two sides. Run after the game, a seed's marks stand from its
/// first round's day to its semi-final: a man a pre-season red banned
/// from that day on misses the semi-final although his ban has run out
/// before it is played, as the original's own dumps of Germany's first
/// season show (1047 of 14/1, sent off in day 19's friendlies and banned
/// two games until day 33, marked 2 on day 33 and kept out of the day-40
/// semi-final).
fn supercup_round_marks(records: &mut Records, data: &crate::data::Data, nation: u16, day: usize, random: &mut Random) {
    use crate::supercup::{FINAL_TIE, TIE, TIES};
    let calendar = &data.calendar;
    let Some(row) = calendar.row(nation, 0) else { return };
    if calendar.entry(row, day) & LISTING_KIND != SUPERCUP_CODE {
        return;
    }
    let round = usize::try_from(calendar.entry(row, day) & 0x3f).unwrap_or(0);
    let tournament = crate::supercup::is_tournament(records, nation);
    if !tournament && round != SUPERCUP_FINAL {
        return;
    }
    let slot = records.countries.slot(usize::from(nation));
    let Some(object) = records.block(&format!("{:#x}[{slot}]", crate::supercup::OBJECT)) else { return };
    let side = |at: usize| (object[at], u16::from_le_bytes([object[at + 2], object[at + 3]]));
    let tie = |k: usize| TIES + k * TIE;
    let mut clubs: Vec<(u8, u16)> = match round {
        0 | 1 => vec![side(tie(round)), side(tie(round) + 4), side(tie(round + 2) + 4)],
        2 | 3 => vec![side(tie(2)), side(tie(2) + 4)],
        _ => vec![side(FINAL_TIE), side(FINAL_TIE + 4)],
    };
    if round == 3 {
        clubs.extend([side(tie(3)), side(tie(3) + 4)]);
    }
    for (country, number) in clubs {
        if country == 0 {
            continue;
        }
        crate::year::note_next_match(records, data, u16::from(country), number, day, random);
        crate::europe_day::mark_for_next(records, calendar, (country, number), day);
        crate::autolineup::line_up_computer(records, data, u16::from(country), number);
        crate::training_day::store_squad(records, (u16::from(country), number));
    }
}

/// England's league cup days on its first league row, coded 0x01 with the
/// round low: rounds over two legs (the second turned, the code's high
/// bit) and single games that decide (0x80000).
pub(crate) const LEAGUE_CUP_CODE: u32 = 0x0100_0000;
const LEAGUE_CUP_DECIDES: u32 = 0x80000;
const ENGLAND: u16 = 0x10;

/// Play England's league cup round when the day is one: its ties the
/// day's list walked and played in the row (`walked`, [`cup_listing`]),
/// each settled as a cup's ([`settle_walked_tie`]: the settlement,
/// `FUN_007108d3`, walks the league cup's code 0x01 as the cup's 0x40,
/// the same `FUN_00744a32` on both sides), the walk having booked the
/// gates as the cup's; a round's deciding day draws the next round at
/// the matchday's very end ([`round_after_day`], from
/// [`crate::cup_results::day`]). It pays no premium: its call of `FUN_006ce00e` passes 1 as the
/// last argument, which skips the block of the trainer's premium, the
/// sponsor's extras and the titles (`FUN_006cebcd`, `FUN_006cec7f`,
/// `FUN_006b50a4`) the cup's 0 runs.
fn league_cup_day(records: &mut Records, data: &crate::data::Data, nation: u16, day: usize, walked: &[sim::Match], random: &mut Random) {
    use crate::cup_draw::LEAGUE_CUP;
    if nation != ENGLAND {
        return;
    }
    let Some(row) = data.calendar.row(nation, 0) else { return };
    let code = data.calendar.entry(row, day);
    if code & 0x7f00_0000 != LEAGUE_CUP_CODE {
        return;
    }
    if records.block(LEAGUE_CUP).is_none() || walked.is_empty() {
        return;
    }
    for m in walked {
        settle_walked_tie(records, data, day, LEAGUE_CUP, LEAGUE_CUP_CODE, m, random);
    }
}

/// A tie's crowd into the biggest-attendance lists — the cup's, the
/// supercup's and England's league cup's alike: only the international
/// one, as the settlement (`FUN_007108d3` at 0x71295c) masks the record's
/// family at +0x20 with `0x7f000000` and compares it against `0x3f`, so
/// that only the league's family nought reaches the league's list. The
/// row's ground is the home club's and its second result stays nought.
fn book_tie_crowd(records: &mut Records, home: (u8, u16), away: (u8, u16), score: [u8; 2], att: i32, code: u32) {
    // The walk marks both clubs' week with a competitive match
    // (`FUN_006f94a2`), and the human managers' counts (`FUN_006f0efd`).
    for (country, number) in [home, away] {
        crate::staff_look::mark_played(records, (u16::from(country), number), false);
    }
    crate::career::book_match(records, home, code, score[0] > score[1]);
    crate::career::book_match(records, away, code, score[1] > score[0]);
    statistics::book_crowd(
        records,
        false,
        u16::from(home.0),
        0,
        home,
        statistics::Crowd {
            attendance: u32::try_from(att.max(0)).unwrap_or(0),
            home: (home.0, home.1 as i16),
            away: (away.0, away.1 as i16),
            goals: score,
            second: [0, 0],
            flags: 0,
        },
    );
}

fn human_slot(records: &Records, country: u8, number: u16) -> Option<usize> {
    records
        .team(u16::from(country), number)
        .filter(|team| team.human() > 0)
        .map(|team| usize::from(team.human()) - 1)
}

/// One walked tie of a national cup or of England's league cup settled as
/// the matchday's end does it (`FUN_007108d3`'s branches for 0x40000000
/// and 0x01000000, alike but for the premiums): the engine's goals into
/// the pairing of the cup object `block` ([`settle_tie`], `FUN_006f0efd`
/// → `FUN_006cdf14`/`FUN_006cee83`), the graded pass's men off the pitch
/// and those who stood out of the youth round, both clubs' week marked
/// with a competitive match, the human managers' counts and the crowd
/// lists ([`book_tie_crowd`]), the clubs' runs (`FUN_0069e937` with 0,
/// the visitor's by its own goals twice, as the original passes them),
/// the goal bonuses and the winner's (`FUN_006ce00e`,
/// [`crate::league_clubs::tie_bonuses`]), the men's cup books
/// ([`book_cup_men`], `FUN_00744a32`) — a cup's
/// goals teach nothing, `FUN_00740aad`'s lessons standing in its
/// league branch —, both clubs' next match noted and their men marked
/// for it (`FUN_00710893`), the travel to a ground not a club's own
/// (`FUN_00622472` with 0) and the drought's talks (`FUN_006a78a3` with
/// 0). The pairing as written, each side's scorers and the referee the
/// human side's club had noted for the tie, taken before the notes.
#[allow(clippy::too_many_arguments)]
fn settle_walked_tie(
    records: &mut Records,
    data: &crate::data::Data,
    day: usize,
    block: &str,
    family: u32,
    m: &sim::Match,
    random: &mut Random,
) -> Option<([u8; PAIRING], [Vec<u16>; 2], Option<i16>)> {
    let at = PAIRINGS + (m.kind & 0xff) as usize * PAIRING;
    let mut tie = records.block(block).and_then(|b| b.get(at..at + PAIRING)).and_then(|p| <[u8; PAIRING]>::try_from(p).ok())?;
    settle_tie(&mut tie, m);
    if let Some(p) = records.block_mut(block).and_then(|b| b.get_mut(at..at + PAIRING)) {
        p.copy_from_slice(&tie);
    }
    let sides = [(m.ids[0] as u8, m.ids[1]), (m.ids[2] as u8, m.ids[3])];
    let [hg, ag] = m.goals.map(|g| g as u8);
    for (which, &(country, number)) in sides.iter().enumerate() {
        let stood: Vec<u16> = sim::stood_men(m, which, records).into_iter().map(|(id, _)| id).collect();
        sim::sat_out_rest(records, (country, number), &stood);
        for &id in &stood {
            crate::training_day::leave_youth_round(records, (u16::from(country), number), id);
        }
    }
    book_tie_crowd(records, sides[0], sides[1], [hg, ag], m.crowd, family);
    tie_month_points(records, m);
    // `FUN_006ce00e` reads a first game's goals at the match's +0x08/+0x09
    // and a second's at +0x0b/+0x0a (its +0x20 bit 0x80000000): this
    // game's alone, the home side's first, either way.
    if family == CUP_CODE {
        crate::honours::history_cup_game(records, u16::from(sides[0].0), sides[0].1, hg, ag);
        crate::honours::history_cup_game(records, u16::from(sides[1].0), sides[1].1, ag, hg);
    }
    crate::europe_day::team_runs(records, sides[0], hg, ag, false);
    crate::europe_day::team_runs(records, sides[1], ag, ag, false);
    let clubs = sides.map(|(country, number)| (u16::from(country), number));
    crate::league_clubs::tie_bonuses(records, clubs, m.goals, (m.kind, family == CUP_CODE), &tie);
    let mut scorers: [Vec<u16>; 2] = Default::default();
    for (which, &(country, number)) in sides.iter().enumerate() {
        book_cup_men(records, (country, number), &m.sides[which], family, |k| data.rules.pitch.kind(k));
        let takers = m.sides[which].goal_book.iter().take_while(|&&(id, _)| id != 0).take(usize::from([hg, ag][which]));
        scorers[which].extend(takers.map(|&(id, _)| id));
    }
    let named = [(sides[0].0, sides[0].1 as i16), (sides[1].0, sides[1].1 as i16)];
    let referee = report::human_side(records, named)
        .and_then(|(c, n)| records.team(c.into(), u16::try_from(n).ok()?))
        .map(|t| t.referee());
    for &(country, number) in &sides {
        crate::year::note_next_match(records, data, u16::from(country), number, day, random);
        crate::europe_day::mark_for_next(records, &data.calendar, (country, number), day);
        crate::autolineup::line_up_computer(records, data, u16::from(country), number);
        crate::training_day::store_squad(records, (u16::from(country), number));
    }
    let ground = (m.home_nation, m.home_id as i16);
    for &(country, number) in &sides {
        if ground != (country, number as i16) {
            crate::europe_day::cup_travel(records, (country, number), ground);
        }
    }
    for &(country, number) in &sides {
        crate::match_dates::after_match(records, (u16::from(country), number), day, false, random);
    }
    Some((tie, scorers, referee))
}

/// A cup tie's points toward the trainer of the month (`FUN_006ce00e` ->
/// `FUN_0040b67b` with 2, both cups alike): its winner's, a draw none.
/// `FUN_006782aa` asks whether the club handed first is the record's first
/// side (+0x00/+0x02 against the club's +0x104/+0x103), not the ground's
/// owner, and `FUN_006ce00e` hands the first side's club first (its +0x5c),
/// so the other branch (which reads the goals the other way round) is
/// never taken here.
fn tie_month_points(records: &mut Records, m: &sim::Match) {
    let side = |k: usize| (m.ids[2 * k] as u8, Some(m.ids[2 * k + 1]));
    let [h, a] = m.goals;
    let winner = match h.cmp(&a) {
        std::cmp::Ordering::Greater => Some(0),
        std::cmp::Ordering::Less => Some(1),
        std::cmp::Ordering::Equal => None,
    };
    if let Some(k) = winner {
        crate::europe_day::month_points(records, side(k));
    }
}

/// A yellow's ban in games (`FUN_00746658`): in [`YELLOW_BANS_LONGER`]
/// three to the league's seventeenth matchday, two to the thirtieth, else
/// one.
fn yellow_ban_games(records: &Records, nation: u16, level: u8) -> u8 {
    let played = League::of(records, nation, level).map_or(0, |l| l.played());
    match played {
        _ if !YELLOW_BANS_LONGER.contains(&nation) => 1,
        ..=17 => 3,
        ..=30 => 2,
        _ => 1,
    }
}

/// A walked game written into its cup pairing: the walk's end copies its
/// goals over the record's (`FUN_006f0efd`: a first game's to +0x08/+0x09,
/// a second's to +0x0a/+0x0b the pairing's way round), and
/// `FUN_006cc255` writes them into the pairing, its winner (+0xd) nought
/// first: a first game stands (0x20) with its extra time's and
/// penalties' bits (0xc0), and where it decides (0x80000), or ends not
/// level where a replay may follow (0x100000), it is decided (0x08) for
/// the second side when that one scored as many or more; a second game
/// stands decided (0x38) for the winner over both games by the sum, then
/// the away goals ([`crate::europe_day::decided`]) — a replay's first
/// game, level, leaves the replay's goals deciding.
fn settle_tie(tie: &mut [u8; PAIRING], m: &sim::Match) {
    let [h, a] = m.goals.map(|g| g as u8);
    let flags = m.flags & (CUP_EXTRA | CUP_SHOOT);
    tie[0xd] = 0;
    if m.kind & CUP_SECOND == 0 {
        (tie[8], tie[9]) = (h, a);
        tie[0xc] = flags | CUP_RESULT;
        if m.kind & CUP_DECIDES != 0 || (m.kind & CUP_REPLAYABLE != 0 && tie[8] != tie[9]) {
            tie[0xd] = u8::from(tie[8] <= tie[9]);
            tie[0xc] |= CUP_PLAYED;
        }
    } else {
        (tie[0xa], tie[0xb]) = (a, h);
        tie[0xd] = u8::from(crate::europe_day::decided(tie) != 1);
        tie[0xc] = flags | CUP_RESULT | CUP_SECOND_PLAYED | CUP_PLAYED;
    }
}

/// The day's cups walked and played as [`play_day`] plays them, no
/// league listed beside them: each country's national cup, its supercup
/// and England's league cup settled from the row, and — as the matchday's
/// end has it — the rounds through drawing their next after.
#[cfg(test)]
fn play_cups(records: &mut Records, data: &crate::data::Data, day: usize, random: &mut Random) {
    let (row, _, cups, _, _) = walk_day(records, data, day, &[], Vec::new(), random);
    for &((nation, family), ref at) in &cups {
        if family == CUP_CODE {
            cup_day(records, data, nation, day, &row[at.clone()], random, &mut Vec::new(), &mut Vec::new());
        } else if family == SUPERCUP_CODE {
            supercup_day(records, data, nation, day, &row[at.clone()], random);
        } else {
            league_cup_day(records, data, nation, day, &row[at.clone()], random);
        }
    }
    for &((nation, family), _) in &cups {
        // A supercup round is set up with the season's start and waits
        // for no drawing on.
        if family == SUPERCUP_CODE {
            continue;
        }
        let Some(first) = data.calendar.row(nation, 0) else {
            continue;
        };
        round_after_day(records, &data.calendar, nation, data.calendar.entry(first, day), random);
    }
}

/// The day's supercups walked and played as [`play_day`] plays them: the
/// row laid with the one tie per country and walked, and each country's
/// span settled from it, no cup settled beside it and no round drawn on.
#[cfg(test)]
fn play_supercups(records: &mut Records, data: &crate::data::Data, day: usize, random: &mut Random) {
    let (row, _, cups, _, _) = walk_day(records, data, day, &[], Vec::new(), random);
    for &((nation, _), ref at) in cups.iter().filter(|((_, family), _)| *family == SUPERCUP_CODE) {
        supercup_day(records, data, nation, day, &row[at.clone()], random);
    }
}

/// The country whose cup cards count as its league's (`FUN_00744de9`,
/// `FUN_00744f69`: club +0x104 0x10).
const LEAGUE_CARDS_IN_CUP: u8 = 0x10;
/// A man's cup ban's kinds (R+0x234, the object's +0x38): a second
/// yellow's, the yellows'.
const CUP_BAN_SECOND_YELLOW: u8 = 0x40;
const CUP_BAN_YELLOWS: u8 = 0x20;
/// His season's cup appearances (R+0x25e, the object's +0x59).
const SEASON_CUP_APPEARANCES: usize = 0x25e;

/// Each man of a club's squad, in its order, after a walked cup tie
/// (`FUN_00744a32` → `FUN_00744a69`), his league ban as the club object
/// loads it ([`cards::league_ban_on_load`]), by the bits the walk left
/// him (R+0x25b). One who did not play (`FUN_00744f69`) serves a game of
/// his league ban as after a league match (`FUN_00744ec1`) in England or
/// where the ban is a red's (0x80), else his cup ban (R+0x234) is
/// cleared; his ban of weeks runs a week shorter either way. One who
/// played counts the tie among his season's cup appearances (R+0x25e)
/// and his career's in the country's slot (R+0x25f); a straight red
/// takes the ban its kind gave at the sending-off (`FUN_00674a06` for the
/// cup's kind, as the league's: [`RED_BANS`], its day the games' weeks
/// and one day ahead; England's league cup's family 0x01, which it does
/// not know, as a European game's, [`crate::europe_day::european_red`]).
/// His card (`FUN_00744de9`): in England the league's
/// counts as after a league match (`FUN_00744bce`); elsewhere a second
/// yellow bans him from the cup (0x40), a straight red counts among his
/// straight reds (R+0x269) and marks the league ban a red's, a human
/// club's length still to come, and a yellow counts (R+0x231) and, the
/// country's cup rule making it the last ([`cards::cup_booked`]), bans him from
/// the cup (0x20). A human club's man who played learns of his place
/// first ([`crate::league_unrest::plays_his_place`], `FUN_00745281`), by
/// `kind`, the kind of position a position makes. Seams as after a league
/// match: the human club's list of its men (`FUN_007441f4`) and its
/// trainer's count of young men played (`FUN_006dd3dd`).
fn book_cup_men(records: &mut Records, (country, number): (u8, u16), side: &sim::Side, family: u32, kind: impl Fn(u8) -> u8) {
    let nation = u16::from(country);
    let Some(t) = records.team(nation, number) else { return };
    let (human, squad, level) = (t.humans() != [0, 0], t.players(), t.level());
    let slot = usize::from(records.countries.slot(usize::from(country)));
    let england = country == LEAGUE_CARDS_IN_CUP;
    let yellow_games = yellow_ban_games(records, nation, level);
    let today = records.globals.day() as i16;
    for id in squad {
        let Some(p) = records.player(id) else { continue };
        let last_yellow = if england {
            cards::league(records, nation, level, p)
        } else {
            let mut q = p.clone();
            let mut counted = q.cup_cards();
            counted[0] = counted[0].wrapping_add(1);
            q.set_cup_cards(counted);
            cards::cup_booked(records, nation, &q)
        };
        let (mut ban, mut on) = cards::league_ban_on_load(records, p);
        let red_kind = side.red_kinds.iter().find(|r| r.0 == id && id != 0).map(|r| r.1);
        let Some(p) = records.player_mut(id) else { continue };
        let bits = p.match_bits();
        if bits & PLAYED == 0 {
            if england || ban[1] & BAN_RED != 0 {
                if ban[0] != 0 {
                    p.set_banned_matchdays(p.banned_matchdays().wrapping_add(1));
                    if ban[0] & BAN_GAMES != 0 {
                        ban[0] -= 1;
                    }
                    if ban[0] & BAN_GAMES == 0 {
                        (ban, on) = ([0, 0], 0);
                    }
                }
            } else {
                p.set_cup_ban(0);
            }
            if p.banned_weeks() > 0 {
                p.set_banned_weeks(p.banned_weeks() - 1);
            }
        } else {
            p.put::<u8>(SEASON_CUP_APPEARANCES, p.get::<u8>(SEASON_CUP_APPEARANCES).wrapping_add(1));
            let mut apps = p.career_cup_appearances();
            if let Some(a) = apps.get_mut(slot) {
                *a = a.wrapping_add(1);
                p.set_career_cup_appearances(apps);
            }
            if human {
                crate::league_unrest::plays_his_place(p, &kind);
            }
            if bits & STRAIGHT_RED != 0
                && let Some(kind) = red_kind
                && family == LEAGUE_CUP_CODE
            {
                crate::europe_day::european_red(p, kind, human);
            } else if bits & STRAIGHT_RED != 0
                && let Some(kind) = red_kind
            {
                let mut games = RED_BANS[(kind & 0x1f) as usize];
                if games > 4 && RED_BANS_SHORTER.contains(&nation) {
                    games = games * 6 / 10;
                }
                ban = [games, kind as u8 | BAN_RED];
                on = today.wrapping_add(1).wrapping_add(i16::from(games) * 7);
            }
            if england {
                let mut counted = p.league_cards();
                if bits & SECOND_YELLOW != 0 {
                    counted[2] = counted[2].wrapping_add(1);
                    ban = [1, BAN_SECOND_YELLOW];
                } else if bits & STRAIGHT_RED != 0 {
                    counted[1] = counted[1].wrapping_add(1);
                    p.put::<u8>(STRAIGHT_REDS, p.get::<u8>(STRAIGHT_REDS).wrapping_add(1));
                    ban = [ban[0] & BAN_GAMES, ban[1] | BAN_RED];
                    on = today.wrapping_add(i16::from(ban[0]) * 7);
                    if human {
                        ban[0] |= 0x80;
                    }
                } else if bits & CAUTIONED != 0 {
                    counted[0] = counted[0].wrapping_add(1);
                    if last_yellow {
                        ban = [yellow_games, ban[1] | BAN_YELLOWS];
                    }
                }
                p.set_league_cards(counted);
            } else if bits & SECOND_YELLOW != 0 {
                p.set_cup_ban(CUP_BAN_SECOND_YELLOW);
            } else if bits & STRAIGHT_RED != 0 {
                p.put::<u8>(STRAIGHT_REDS, p.get::<u8>(STRAIGHT_REDS).wrapping_add(1));
                ban[1] |= BAN_RED;
                if human {
                    ban[0] |= 0x80;
                }
            } else if bits & CAUTIONED != 0 {
                let mut counted = p.cup_cards();
                counted[0] = counted[0].wrapping_add(1);
                p.set_cup_cards(counted);
                if last_yellow {
                    p.set_cup_ban(CUP_BAN_YELLOWS);
                }
            }
        }
        p.set_league_ban(ban);
        p.set_sent_off_on(on);
    }
}

/// Score a league's next matchday and write it to its block: the four goal
/// bytes of each pair, the count of matchdays played, and the crowd — the
/// matchday's gates together, as the original keeps them by the hundred
/// and fifty thousand — then the places the table shows after the
/// matchday, and each club's season record, goals and table place. Every
/// home club books its gate: the attendance on its played matches, the
/// money on its season's takings, and the league's attendance row
/// follows. Each match leaves its mark on its players: appearances and
/// scorers' goals in their records, and in the league's top-scorers list.
/// Both clubs keep their gate figures: the home club its crowd, income and
/// the visiting fans, the away club the travelling gate of the game. The
/// human's year calendar fills the day's fixture with the new score, its
/// flag saying the result stands. `walked` holds the league's matches as
/// the day's row played them ([`walk_row`]), in the order of its open
/// pairs: their goals (+0x0e/+0x10) and half (+0x12/+0x13) stand as the
/// results, the men the walk picked for the doping control are tested,
/// and the walk's wear stands for the eleven's (`FUN_007108d3`); without
/// it each pair's goals are drawn ([`goals`]) and no control is held.
fn settle(
    records: &mut Records,
    nation: u16,
    level: u8,
    (day, calendar): (usize, &Calendar),
    data: &crate::data::Data,
    walked: Option<&[sim::Match]>,
    random: &mut Random,
    controls: &mut Vec<crate::doping_control::Control>,
    reports: &mut Vec<report::Played>,
) -> Vec<Faced> {
    let rules = &data.rules;
    let individual = &rules.individual;
    // The league's first match of the day clears its Elf des Tages
    // (`FUN_00635aaf`); its matches fill it below.
    crate::day_eleven::clear(records, (nation, level));
    let Some(league) = League::of(records, nation, level) else {
        return Vec::new();
    };
    let Some(name) = League::block_name(records, nation, level) else {
        return Vec::new();
    };
    let games = league.open_games();
    if !games.is_empty() {
        crate::league_records::open_matchday(records, (nation, level));
    }
    let Some(league) = League::of(records, nation, level) else {
        return Vec::new();
    };
    // The byte where each place writes its place after this matchday, and
    // where the count and the crowd stand — all taken before the count is
    // raised, since they lie on the matchday as it was played.
    let strengths: Vec<[i16; 4]> = (0..league.teams())
        .map(|place| {
            let held = records
                .team(nation, league.team(place) as u16)
                .map(|team| team.strengths())
                .unwrap_or(EVEN);
            if held == [0; 4] { EVEN } else { held }
        })
        .collect();
    let places: Vec<Option<usize>> = (0..league.teams())
        .map(|place| league.place_slot(place))
        .collect();
    let played_at = league.played_slot();
    let crowd_at = league.crowd_slot();
    let played = (league.played() + 1) as i16;
    // The row of this matchday in the players' forty-six.
    let md = usize::from(league.played());
    let matchday = i32::try_from(league.played() + 1).unwrap_or(0);
    let walked = walked.filter(|row| row.len() == games.len());
    let scored: Vec<[u8; 4]> = match walked {
        Some(row) => row
            .iter()
            .map(|m| {
                let [home, away] = m.goals.map(|g| u8::try_from(g.max(0)).unwrap_or(u8::MAX));
                [home, away, m.half[0], m.half[1]]
            })
            .collect(),
        None => games
            .iter()
            .map(|&(home, away, _)| {
                let (full, half) = goals(strengths[home], strengths[away], HOME_EDGE, random);
                let (a_full, a_half) = goals(strengths[away], strengths[home], -HOME_EDGE, random);
                [full, a_full, half, a_half]
            })
            .collect(),
    };
    // The gate each home club books for its match — the attendance, the
    // money and the stadium it fills — reckoned before the block and the
    // clubs are written.
    let homes: Vec<u16> = games.iter().map(|&(home, _, _)| league.team(home) as u16).collect();
    let aways: Vec<u16> = games.iter().map(|&(_, away, _)| league.team(away) as u16).collect();
    // A walked match's ground took its crowd in the walk, which booked
    // its gate too (`FUN_0078b26c`, [`crate::crowd::league_gate`]).
    let booked: Vec<(i32, i32, i32)> = homes
        .iter()
        .enumerate()
        .map(|(k, &team)| match (records.team(nation, team), walked.and_then(|row| row.get(k))) {
            (Some(_), Some(m)) => (m.crowd, m.gate, capacity(records, nation, team)),
            (Some(t), None) => {
                let cap = capacity(records, nation, team);
                let att = attendance(t, cap, random);
                (att, tickets::booked_gate(records, t, att, matchday), cap)
            }
            (None, _) => (0, 0, 0),
        })
        .collect();
    let crowd: i32 = booked.iter().map(|&(att, _, _)| att).sum();
    let att_slot = statistics::attendance_slot(records, nation, level);
    if let Some(block) = records.block_mut(&name) {
        for ((_, _, at), result) in games.iter().zip(&scored) {
            if let Some(slot) = block.get_mut(*at..*at + 4) {
                slot.copy_from_slice(result);
            }
        }
        if let Some(slot) = block.get_mut(played_at..played_at + 2) {
            slot.copy_from_slice(&played.to_le_bytes());
        }
        if let Some(slot) = block.get_mut(crowd_at..crowd_at + 4) {
            slot.copy_from_slice(&crowd.to_le_bytes());
        }
        // The matchday's total goals stand for the betting shop's goals'
        // tip to guess at (`FUN_007811c5` reads the field at +0x18).
        let goals: i16 = scored.iter().map(|g| i16::from(g[0]) + i16::from(g[1])).sum();
        let at = crate::opponent::LEAGUE_FIELDS + 0x18;
        if let Some(slot) = block.get_mut(at..at + 2) {
            slot.copy_from_slice(&goals.to_le_bytes());
        }
    }
    crate::league_records::book_matchday_crowd(records, (nation, level), crowd);
    if let Some(row) = walked {
        crate::league_records::walk_first_scorer(records, (nation, level), row);
    }
    let nat = u8::try_from(nation).unwrap_or(0);
    let takings: Vec<(i32, i32)> = booked.iter().map(|&(att, money, _)| (att, money)).collect();
    let mut visiting = Vec::with_capacity(games.len());
    for (k, ((((home, _, _), (&team, (att, money, cap))), &away), &result)) in
        games.iter().zip(homes.iter().zip(booked)).zip(&aways).zip(&scored).enumerate()
    {
        // The visiting fans: the walk's ground took them (the match
        // record's +0x54, `FUN_0078d3e0`). Unwalked, a part of the away
        // club's own plan (save A reads 3926 with the away club planning
        // 34000), never more than came to the ground, drawn over the plan.
        let walk = walked.and_then(|row| row.get(k));
        let fans = match walk {
            Some(m) => m.visitors,
            None => {
                let plan = records
                    .team(nation, away)
                    .map_or(0, |a| a.get::<i32>(PLAN_ATTENDANCE + CLUB_TO_TEAM));
                let luck = 8 + i32::try_from(random.below(7)).unwrap_or(8);
                let fans = plan.max(0).wrapping_mul(luck) / 100;
                fans.clamp(0, att.max(0))
            }
        };
        visiting.push(fans);
        // The home club: its gate held among its gates, the money booked,
        // and — where it has a human's extra block — the visiting fans and
        // the gate's income of this home game, as the statistics pages
        // read them (the match record's +0x54 and +0x3c into extra +0x3f4
        // and +0x450, `FUN_007108d3`).
        // A human's home club against a computer's keeps its manager's
        // share of the gate back for his black cash box, at most all of it
        // and never below nought (`FUN_0078b26c` with `FUN_0069c90c`,
        // `FUN_0069c869`): ftol of the gate as a float times the share.
        // The walk booked a walked match's gate and kept share itself.
        let human = |n: u16| records.team(nation, n).map_or(0, |t| t.humans()[0]);
        let kept = match (human(team), human(away), walk) {
            (h, 0, None) if h > 0 => records.managers.get(usize::from(h) - 1).map_or(0, |m| {
                ((money as f32 as f64 * f64::from(m.gate_kept())) as i32).max(0)
            }),
            _ => 0,
        };
        if kept > 0
            && let Some(m) = usize::from(human(team)).checked_sub(1).and_then(|i| records.managers.get_mut(i))
        {
            m.set_black_cash(m.black_cash().wrapping_add(kept));
        }
        let mut host = (0usize, 0u8);
        if let Some(t) = records.team_mut(nation, team) {
            if walk.is_none() {
                let old = t.get::<i32>(BOOKED_LEAGUE + CLUB_TO_TEAM);
                t.put::<i32>(BOOKED_LEAGUE + CLUB_TO_TEAM, old.wrapping_add(money - kept));
            }
            let held = usize::from(t.home_games());
            let mut gates = t.gates();
            if let Some(entry) = gates.get_mut(held) {
                *entry = att;
                t.set_gates(gates);
            }
            t.set_home_games(u8::try_from(held + 1).unwrap_or(u8::MAX));
            host = (held, t.human());
        }
        if host.1 > 0
            && let Some(x) = records.extras.get_mut(usize::from(host.1) - 1)
        {
            let mut fan_gates = x.fan_gates();
            let mut incomes = x.home_incomes();
            // The income of the game: the gate as if every place paid
            // (+0x3c, written over the paid +0x38 in `FUN_007108d3`).
            if let (Some(f), Some(m)) = (fan_gates.get_mut(host.0), incomes.get_mut(host.0)) {
                *f = fans;
                *m = walk.map_or(money, |w| w.gross);
                x.set_fan_gates(fan_gates);
                x.set_home_incomes(incomes);
            }
        }
        // The away club: its count of away games up, and the gate of the
        // travelling — the whole gate at the opponent's ground, the match
        // record's +0x34 into extra +0x398 (`FUN_0063f09b`).
        let mut guest = (0usize, 0u8);
        if let Some(a) = records.team_mut(nation, away) {
            let held = usize::from(a.away_games());
            a.set_away_games(u8::try_from(held + 1).unwrap_or(u8::MAX));
            guest = (held, a.human());
        }
        if guest.1 > 0
            && let Some(x) = records.extras.get_mut(usize::from(guest.1) - 1)
        {
            let mut away_gates = x.away_gates();
            if let Some(entry) = away_gates.get_mut(guest.0) {
                *entry = att;
                x.set_away_gates(away_gates);
            }
        }
        if let Some(slot) = att_slot {
            statistics::book_attendance(records, slot, *home, att, cap);
        }
        // The crowd goes into the biggest-attendance lists: the league's
        // own and the international one, as the original's settlement of
        // the day's record reaches both. The ground is the home club's,
        // and the row's second result — the other leg's score — stays
        // nought for a league match.
        statistics::book_crowd(
            records,
            true,
            nation,
            level,
            (nat, team),
            statistics::Crowd {
                attendance: u32::try_from(att.max(0)).unwrap_or(0),
                home: (nat, team as i16),
                away: (nat, away as i16),
                goals: [result[0], result[1]],
                second: [0, 0],
                flags: 0,
            },
        );
    }
    // What the goals leave on the players of both sides, and the human
    // clubs' reports of their matches (`FUN_00550f29`), the matchday from
    // 0 their kind.
    let mut reported = Vec::new();
    for (k, ((((&home, &away), result), &(attendance, gate)), &fans)) in
        homes.iter().zip(&aways).zip(&scored).zip(&takings).zip(&visiting).enumerate()
    {
        let worn = walked.and_then(|row| row.get(k));
        // The match's goals and crowd in the league's records of the
        // season and the matchday, before the clubs take it.
        crate::league_records::book_goals(records, (nation, level), [result[0], result[1]]);
        let ground = capacity(records, nation, home);
        crate::league_records::book_gate(records, (nation, level), home, attendance, ground);
        // Both clubs' last match into their team records (`FUN_0063fa32`
        // at 0x710a40): the sides, each with its club's league beside its
        // country byte (+0x01/+0x05, `FUN_0063e2df`, which the listing
        // writes and the walk's row leaves nought), the goals at
        // +0x08/+0x09, the referee the walk gave a marked match.
        let mut game = [0u8; 0xe];
        game[0] = nat;
        game[1] = crate::betting::level_of(records, (nation, home));
        game[2..4].copy_from_slice(&home.to_le_bytes());
        game[4] = nat;
        game[5] = crate::betting::level_of(records, (nation, away));
        game[6..8].copy_from_slice(&away.to_le_bytes());
        (game[8], game[9]) = (result[0], result[1]);
        let referee = worn.map_or(0, |m| m.referee_id as u8);
        crate::league_clubs::last_match(records, (nation, home), 0, &game, true, referee);
        crate::league_clubs::last_match(records, (nation, away), 1, &game, true, referee);
        // The walk marks both clubs' week with a league match
        // (`FUN_006f94a2`).
        for club in [home, away] {
            crate::staff_look::mark_played(records, (nation, club), true);
        }
        crate::career::book_match(records, (nat, home), 0, result[0] > result[1]);
        crate::career::book_match(records, (nat, away), 0, result[1] > result[0]);
        // Both clubs' runs, moods, premiums and bonuses by the result,
        // before its fans (`FUN_007108d3` up to `FUN_00717388`).
        crate::league_clubs::book(records, (nation, level), (home, away), [result[0], result[1]], worn, random);
        fans_after(records, (nat, home), (nat, away), i16::from(result[0]) - i16::from(result[1]), attendance, random);
        // The sides' chances after the fans (the match record's +0x95 and
        // +0x289 on club +0xd8c and its matchday rows).
        let chances = worn.map_or([0, 0], |m| [m.sides[0].chances, m.sides[1].chances]);
        crate::league_clubs::book_chances(records, nation, (home, away), chances, md);
        // A match the replica did not walk has no minutes to its goals.
        if let Some(m) = worn {
            crate::league_clubs::book_goal_minutes(records, nation, (home, away), &m.goal_log);
        }
        let scorers = match worn {
            Some(m) => settle_men(records, nation, level, (day, calendar), (home, away), m, individual, random, controls),
            None => mark_match(records, nation, level, md, home, away, result[0], result[1], individual, random),
        };
        // The referee of the match the report names, the one the human
        // side's club noted for it (the match record's +0x44e), before
        // both clubs note their next match at once (`FUN_00710893` →
        // `FUN_0062bfc9`, home first): a human club's referee for that
        // one is drawn and booked here, so the day's end, noting it again
        // (`FUN_0062c74b`), finds him booked. A computer club then lines
        // up for that match with its men as the match left them
        // (`FUN_00710893` → `FUN_0042a76e`), and the save keeps that
        // eleven until the next kick-off lines it up again.
        let sides = [(nat, home as i16), (nat, away as i16)];
        let referee = report::human_side(records, sides)
            .and_then(|(c, n)| records.team(c.into(), u16::try_from(n).ok()?))
            .map(|t| t.referee());
        // The club's release behind it (`FUN_006cc3bf`'s `FUN_0063df96`)
        // stores its whole squad back, so an injury or an absence run out
        // ends for the men the match left out too.
        for club in [home, away] {
            crate::year::note_next_match(records, data, nation, club, day, random);
            crate::autolineup::line_up_computer(records, data, nation, club);
            crate::training_day::store_squad(records, (nation, club));
        }
        // The visitor's travel to the match's ground (+0x28, `FUN_00622472`
        // with 0 at 0x711ae4), as a cup side's.
        let ground = worn.map_or((nat, home as i16), |m| (m.home_nation, m.home_id as i16));
        crate::europe_day::cup_travel(records, (nat, away), ground);
        // Both sides' men offered for the league's Elf des Tages, the
        // keepers first (`FUN_005dc8ef`).
        crate::day_eleven::after_match(records, &rules.pitch, (nation, level), (home, away), [result[0], result[1]], chances);
        // What the match leaves on the minds of both squads' men, home
        // first (`FUN_00770bae` twice, after the men's books). The
        // league's count it reads (`FUN_00692744`) is the block's, which
        // takes the matchday only as the first match writes its league
        // back (`FUN_0069238b`): that match still reads the days before.
        // The dates the match books for both squads' men, home first
        // (`FUN_006a78a3` twice, before their minds take it).
        for club in [home, away] {
            crate::match_dates::after_match(records, (nation, club), day, true, random);
        }
        let counted = if k == 0 { md } else { md + 1 };
        for club in [home, away] {
            crate::league_unrest::after_match(records, &rules.discipline.mood, |k| rules.pitch.kind(k), (nation, club), counted, random);
        }
        // The home club's free tickets served their game (club +0x9e8,
        // `FUN_007108d3` after `FUN_00770bae`).
        if let Some(t) = records.team_mut(nation, home) {
            t.put::<i16>(FREE_TICKETS, 0);
        }
        crate::league_records::count_result(records, (nation, level), [result[0], result[1]]);
        // Which way both clubs' fans' class leans, home first, read after
        // the first match has written the league's count back.
        for club in [home, away] {
            crate::fan_trend::after_match(records, &rules.league, (nation, club), md + 1);
        }
        crate::honours::history_league_game(records, nation, home, result[0], result[1]);
        crate::honours::history_league_game(records, nation, away, result[1], result[0]);
        // A side the other let score nothing keeps a clean sheet, home
        // first (`FUN_0069e5a5` on the match's +0x10, then its +0xe).
        for (club, against) in [(home, result[1]), (away, result[0])] {
            if against == 0
                && let Some(t) = records.team_mut(nation, club)
            {
                t.put::<u8>(CLEAN_SHEETS, t.get::<u8>(CLEAN_SHEETS).wrapping_add(1));
            }
        }
        // Then the scorers of a first-league home side's match go to the
        // most goals in a match (`FUN_007250cb`).
        crate::goals_in_a_match::after_match(records, nation, home, away);
        // The human sides' reports are written once the day's matches
        // are all settled (`FUN_00550f29` after `FUN_007108d3`'s loop).
        if let Some(club) = report::human_side(records, sides) {
            reports.push(report::Played {
                sides,
                goals: [result[0], result[1]],
                half: [result[2], result[3]],
                kind: md as u32,
                attendance,
                gate,
                scorers,
                // the walk drew the reports' stations before the match
                stations: worn.and_then(|m| m.stations),
                referee,
                counts: worn.map(report::Counts::of),
                tv: worn.map_or([0; 2], |m| m.tv),
                tv_share: worn.map_or(0, |m| m.tv_share),
                record: worn.map(sim::Match::record),
                best: worn.map_or(0, |m| m.best_man),
                goal_rows: worn.map(|m| m.goal_rows[..usize::from(m.goal_rows_len)].to_vec()),
                events: worn.map_or(Vec::new(), |m| m.events[..usize::from(m.events_len)].to_vec()),
                ..Default::default()
            });
            reported.push(Faced { club, sides, attendance, fans: Some(fans), half: [result[2], result[3]] });
        }
    }
    // Every offered Toto match keeps its result, wherever it stands in
    // the offer, so the settlement can pay the tips (`FUN_0078017d`).
    for (&[hg, ag, _, _], (&home, &away)) in scored.iter().zip(homes.iter().zip(&aways)) {
        crate::betting::matchday_result(records, (nat, home), (nat, away), (hg, ag));
    }
    // The human's year calendar keeps the matchday's result: the season's
    // booking named the fixture on the day's entry — kind 6, the matchday
    // plain as its code — and the played match fills its score in, the
    // flag saying the result stands (0x20; the cup's 0x08 stays off).
    for ((&team, &away), &[hg, ag, _, _]) in homes.iter().zip(&aways).zip(&scored) {
        let mut slots: Vec<usize> = Vec::new();
        for number in [team, away] {
            if let Some(slot) = human_slot(records, u8::try_from(nation).unwrap_or(0), number)
                && !slots.contains(&slot)
            {
                slots.push(slot);
            }
        }
        let code = u32::try_from(matchday).unwrap_or(0);
        for slot in slots {
            let Some(cal) = records.calendars.get_mut(slot) else {
                continue;
            };
            let mut e = cal.entry(day);
            if e[0] != YEAR_MATCH
                || u32::from_le_bytes([e[4], e[5], e[6], e[7]]) != code
                || e[YEAR_HOME + 2..YEAR_HOME + 4] != team.to_le_bytes()
                || e[YEAR_AWAY + 2..YEAR_AWAY + 4] != away.to_le_bytes()
            {
                continue;
            }
            e[YEAR_GOALS] = hg;
            e[YEAR_GOALS + 1] = ag;
            e[YEAR_FLAGS] |= YEAR_RESULT;
            cal.set_entry(day, e);
        }
    }
    // And the day has served: one match off every suspension of the
    // clubs that played. A card drawn this day set its count two matches
    // high — the day itself among them — so that one still stands when
    // the next matchday picks its men. A walked match's men were marked
    // for their next match instead ([`settle_men`]).
    for &team in homes.iter().chain(&aways).filter(|_| walked.is_none()) {
        let squad =
            records.team(nation, team).map(|t| t.players()).unwrap_or_default();
        for id in squad {
            if let Some(p) = records.player_mut(id) {
                let old = p.suspension();
                if old & 0x3f != 0 {
                    p.set_suspension((old & 0xc0) | ((old & 0x3f) - 1));
                }
            }
        }
    }
    // The table as it stands after the matchday, and the places its rows
    // write into the blocks' history.
    let Some(league) = League::of(records, nation, level) else {
        return reported;
    };
    let rows = statistics::table(records, &league, ALL);
    if let Some(block) = records.block_mut(&name) {
        for (place, rank) in rows.iter().enumerate().map(|(rank, row)| (row.place, rank + 1)) {
            if let Some(at) = places.get(place).and_then(|slot| *slot)
                && let Some(byte) = block.get_mut(at)
            {
                *byte = rank as u8;
            }
        }
    }
    for (rank, row) in rows.iter().enumerate() {
        let record = [
            u8::try_from(row.won).unwrap_or(u8::MAX),
            u8::try_from(row.drawn).unwrap_or(u8::MAX),
            u8::try_from(row.lost).unwrap_or(u8::MAX),
        ];
        let goals = [
            u8::try_from(row.goals_for).unwrap_or(u8::MAX),
            u8::try_from(row.goals_against).unwrap_or(u8::MAX),
        ];
        if let Some(team) = records.team_mut(nation, row.team as u16) {
            team.set_record(record);
            team.set_goals(goals);
            team.set_table_place(rank as u8 + 1);
            team.put::<u8>(PLACE_HISTORY + md, rank as u8 + 1);
        }
    }
    reported
}

/// The table place after each matchday of the season, a byte each from
/// the first (team +0x2ca, `FUN_0063ece9` writing +0x2c9 plus the count
/// played, from `FUN_00728fd9`'s table); the season's start clears it.
const PLACE_HISTORY: usize = 0x2ca;

/// The free tickets a club gave away for its next home game (club
/// +0x9e8, team +0x25c), and the fans its merchandise sells to (club
/// +0x9e4, a human club's extra block +0x89c; a computer club's the
/// team record does not keep).
const FREE_TICKETS: usize = 0x25c;
const MERCHANDISE_FANS: usize = 0x89c;
/// The league matches a club kept its goal clean in (team +0x338, a byte
/// the season's start clears), which the statistics' clean-sheet page
/// reads.
const CLEAN_SHEETS: usize = 0x338;

/// What a league match leaves the clubs' fans (`FUN_00717388` with the
/// match's crowd, +0x34): the home club's become ninety and a draw below
/// 21 hundredths of the crowd, the winner's then a fifth more and the
/// loser's three tenths fewer — the away club's as they stood. Drawn
/// for every match, whether or not a club keeps its figure.
fn fans_after(records: &mut Records, home: (u8, u16), away: (u8, u16), lead: i16, crowd: i32, random: &mut Random) {
    let r = random.below(21) as i32;
    let extra = |records: &Records, (country, number): (u8, u16)| {
        records.team(country.into(), number).and_then(|t| usize::from(t.human()).checked_sub(1))
    };
    let fans = |records: &mut Records, slot: Option<usize>, f: &dyn Fn(i32) -> i32| {
        if let Some(e) = slot.and_then(|s| records.extras.get_mut(s)) {
            let v = f(e.get::<i32>(MERCHANDISE_FANS));
            e.put::<i32>(MERCHANDISE_FANS, v);
        }
    };
    let (h, a) = (extra(records, home), extra(records, away));
    fans(records, h, &|_| ((r + 90).wrapping_mul(crowd) as u32 / 100) as i32);
    let (more, fewer) = match lead {
        1.. => (h, a),
        ..0 => (a, h),
        0 => return,
    };
    fans(records, more, &|v| v.wrapping_mul(12) / 10);
    fans(records, fewer, &|v| v.wrapping_mul(7) / 10);
}

/// The second half's fans of the human clubs (`FUN_0071727e` on half
/// week 48, `FUN_00717438`): each with a home game so far gets ninety and
/// a draw below 21 hundredths of its mean home gate (club +0xd24 the
/// games, the i32 gates from +0xd28; the team's +0x260 and +0x264), in
/// the order of the human clubs' list (`FUN_006355f4`). The gates hold 23.
pub(crate) fn fans_from_gates(records: &mut Records, random: &mut Random) {
    const HOME_GAMES: usize = 0x260;
    const HOME_GATES: usize = 0x264;
    const GATES: u8 = 23;
    for (country, number) in crate::statistics::human_clubs(records) {
        let Some(team) = u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)) else { continue };
        let games = team.get::<u8>(HOME_GAMES);
        if games == 0 {
            continue;
        }
        let sum = (0..usize::from(games.min(GATES))).fold(0i32, |s, k| s.wrapping_add(team.get::<i32>(HOME_GATES + 4 * k)));
        let mean = sum / i32::from(games);
        let slot = usize::from(team.human()).checked_sub(1);
        let r = random.below(21) as i32;
        if let Some(e) = slot.and_then(|s| records.extras.get_mut(s)) {
            e.put::<i32>(MERCHANDISE_FANS, ((r + 90).wrapping_mul(mean) as u32 / 100) as i32);
        }
    }
}

/// Weights a goal is drawn by, over the position: nought for the keeper,
/// little for the defence, most for the attack — times the player's
/// strength. The positions run 1 to 10, keeper to striker; the special
/// kinds from 11 on (the exe's table at 0x89e23c) count among the attack.
const KIND_WEIGHTS: [u32; 11] = [0, 0, 1, 1, 1, 2, 2, 3, 4, 5, 6];

/// The minute the replica's substitutions take place at: the original
/// substitutes inside its engine (`FUN_006f8dc7` reading the minute at
/// the man's +0x58), which the league matches do not walk yet; Probe1's
/// first league day (the oracle's day 42) took its three men off between
/// the sixtieth and the eightieth minute and brought two of them on for
/// less than thirty.
const SUB_MINUTE: i32 = 70;

/// What a scored match leaves on its players: the eleven each side puts
/// on the pitch stand for their league match (+0x253) and their run of
/// matches in a row (+0x34e), broken for those listed but not picked;
/// every goal goes to one of the eleven, drawn over their weights — the
/// scorer's weight is his strength times his position's kind — and stands
/// in his season's league goals (+0x23c), his goals in the last match
/// (+0x249), his home goals when his side played at home (+0x252), and in
/// the league's top-scorer list. Each man on the pitch — the eleven and
/// the one to three who came on for the weakest of them — keeps his row of
/// the matchday (+0x319: starter, substitution touched, grade, card) with
/// his goals of it in +0x2eb; one to three substitutions a side, grades,
/// cards and the suspensions they bring are the replica's own, held to
/// what the saves read. The fitness its men keep follows the graded
/// pass ([`crate::sim::competition_wear`]). A match the day's row walked
/// books its men from the walk instead ([`settle_men`]).
fn mark_match(
    records: &mut Records,
    nation: u16,
    level: u8,
    md: usize,
    home: u16,
    away: u16,
    full: u8,
    a_full: u8,
    individual: &IndividualTables,
    random: &mut Random,
) -> [Vec<u16>; 2] {
    let mut scorers: [Vec<u16>; 2] = Default::default();
    for (team, goals, at_home) in [(home, full, true), (away, a_full, false)] {
        let squad = records
            .team(nation, team)
            .map(|t| t.players())
            .unwrap_or_default();
        let eleven: Vec<u16> = eleven(&squad, records);
        let weights: Vec<u32> = eleven
            .iter()
            .map(|&id| {
                records.player(id).map_or(0, |p| {
                    u32::from(p.strength()) * KIND_WEIGHTS[usize::from(p.positions()[0]).min(10)]
                })
            })
            .collect();
        let mut scored = vec![0u8; eleven.len()];
        let counted = vec![0u8; eleven.len()];
        let mut takers: Vec<(u16, i16)> = Vec::new();
        for _ in 0..usize::from(goals) {
            let Some(k) = draw(&weights, random) else {
                break;
            };
            scored[k] = scored[k].saturating_add(1);
            takers.push((eleven[k], -1));
        }
        for (id, kind) in takers {
            scorers[usize::from(!at_home)].push(id);
            book_scorer(records, (nation, level), team, (id, kind), individual);
            // A drawn match has no figures of the match on its men to
            // weigh, so its goals go one by one into the top scorers.
            let names = records.player(id).map(|p| (p.first_name(), p.last_name()));
            if let Some((first, last)) = names {
                statistics::book_goal(records, nation, level, id, first, last, u8::try_from(team).unwrap_or(0));
            }
        }
        // The side's substitutions: one to three of the strongest waiting
        // men replace the weakest field men of the eleven. The original
        // substitutes at its manager's word; the replica takes the
        // strongest who wait.
        let strength = |id: u16| u32::from(records.player(id).map_or(0, |p| p.strength()));
        let mut bench: Vec<u16> = squad
            .iter()
            .copied()
            .filter(|&id| !eleven.contains(&id) && available(records, id))
            .collect();
        bench.sort_by_key(|&id| std::cmp::Reverse(strength(id)));
        let mut field: Vec<u16> = eleven
            .iter()
            .copied()
            .filter(|&id| {
                records.player(id).is_some_and(|p| p.positions()[0] != world::GOALKEEPER)
            })
            .collect();
        field.sort_by_key(|&id| strength(id));
        let subs = (1 + usize::try_from(random.below(3)).unwrap_or(1))
            .min(field.len())
            .min(bench.len());
        let outs: Vec<u16> = field.iter().copied().take(subs).collect();
        let ins: Vec<u16> = bench.iter().copied().take(subs).collect();
        // The matchday row of every man on the pitch (R+0x319): bit 6 he
        // started, bit 7 a substitution touched him — off for a starter,
        // on for one coming in —, bits 2 to 5 his grade in half steps,
        // the low two his card: 1 yellow, 2 yellow-red, 3 red. His goals
        // of the matchday stand in the high nibble of R+0x2eb, his
        // coming-ons counted at +0x254, his grade of the last match at
        // +0x273. The original writes these from its match engine; the
        // grades (four to eleven half steps about the mean, as the saves
        // read), the cards — a yellow to about a ninth of the men, the
        // reds and yellow-reds far rarer — and the substitutions are the
        // replica's own. A red or yellow-red suspends, and so does every
        // rule's worth of yellows; the suspension counts the matchday
        // just played among its matches, which settle serves off at the
        // day's end.
        let appearances: Vec<(u16, u8, u8, bool, bool)> = eleven
            .iter()
            .zip(scored.iter().zip(&counted))
            .map(|(&id, (&n, &c))| (id, n, c, true, outs.contains(&id)))
            .chain(ins.iter().map(|&id| (id, 0, 0, false, false)))
            .collect();
        for (id, n, counted, starter, went_off) in appearances {
            let grade = (5 + u32::from(random.below(5)) + u32::from(n)).min(11) as u8;
            let card = if random.below(110) == 0 {
                3
            } else if random.below(340) == 0 {
                2
            } else if random.below(9) == 0 {
                1
            } else {
                0
            };
            // Whether this yellow is the country's rule's last: drawn over
            // the cards as they would stand with it (`cards::league`).
            let suspends_yellow = card == 1
                && records.player(id).is_some_and(|p| {
                    let mut q = p.clone();
                    let mut counted = q.league_cards();
                    counted[0] = counted[0].saturating_add(1);
                    q.set_league_cards(counted);
                    cards::league(records, nation, level, &q)
                });
            if let Some(p) = records.player_mut(id) {
                p.set_league_matches(p.league_matches().saturating_add(1));
                p.set_matches_stood(p.matches_stood().saturating_add(1));
                p.set_matches_in_a_row(p.matches_in_a_row().saturating_add(1));
                p.set_last_goals(n);
                p.set_grade(grade);
                if !starter {
                    let mut less = p.league_less();
                    less[0] = less[0].saturating_add(1);
                    p.set_league_less(less);
                }
                if n > counted {
                    let mut goals = p.goals();
                    goals[0] = goals[0].saturating_add(n - counted);
                    p.set_goals(goals);
                    if at_home {
                        p.set_home_goals(p.home_goals().saturating_add(n - counted));
                    }
                }
                if md < p.matchdays().len() {
                    let mut bytes = p.matchdays();
                    let mut nibbles = p.matchday_goals();
                    bytes[md] =
                        (if starter { 0x40 } else { 0x80 }) | (grade << 2) | card;
                    if went_off {
                        bytes[md] |= 0x80;
                    }
                    nibbles[md] = n << 4;
                    p.set_matchdays(bytes);
                    p.set_matchday_goals(nibbles);
                }
                if card != 0 {
                    let mut cards = p.league_cards();
                    match card {
                        1 => cards[0] = cards[0].saturating_add(1),
                        2 => cards[2] = cards[2].saturating_add(1),
                        _ => cards[1] = cards[1].saturating_add(1),
                    }
                    p.set_league_cards(cards);
                    if card >= 2 || suspends_yellow {
                        let old = p.suspension();
                        let low = ((u32::from(old & 0x3f) + 2).min(63)) as u8;
                        p.set_suspension((old & 0xc0) | low);
                    }
                }
            }
        }
        // What the match leaves on the squad's fitness (`FUN_006f86e1`,
        // [`crate::sim::competition_wear`]): the eleven stand the ninety
        // minutes, the men the replica's substitutions touch split them at
        // [`SUB_MINUTE`], and the rest lose a condition step.
        let mut minutes: Vec<(u16, i32)> =
            eleven.iter().map(|&id| (id, if outs.contains(&id) { SUB_MINUTE } else { 90 })).collect();
        minutes.extend(ins.iter().map(|&id| (id, 90 - SUB_MINUTE)));
        let club = (u8::try_from(nation).unwrap_or(0), team);
        sim::competition_wear(records, club, &minutes, false);
        // The men who stood leave the youth round (`FUN_007471bd`),
        // in the squad's order as the graded pass walks them.
        for &id in squad.iter().filter(|id| eleven.contains(id) || ins.contains(id)) {
            crate::training_day::leave_youth_round(records, (nation, team), id);
        }
        for &id in squad
            .iter()
            .filter(|&id| !eleven.contains(&id) && !ins.contains(&id))
        {
            if let Some(p) = records.player_mut(id) {
                p.set_matches_in_a_row(0);
                // The man who sat the matchday out keeps a nought row —
                // the saves read no leftovers of older seasons in it.
                if md < p.matchdays().len() {
                    let mut bytes = p.matchdays();
                    bytes[md] = 0;
                    p.set_matchdays(bytes);
                }
                if md < p.matchday_goals().len() {
                    let mut nibbles = p.matchday_goals();
                    nibbles[md] = 0;
                    p.set_matchday_goals(nibbles);
                }
            }
        }
    }
    scorers
}

/// What a league goal leaves beside the scorer's own counters: its
/// lesson by the goal's kind (`FUN_00740aad`; a drawn goal names none,
/// so only Torinstinkt) and the season's first scorer of a low league
/// for the Toto's scorer tip, once (`FUN_00692045` writes the field at
/// +0x1a04).
fn book_scorer(
    records: &mut Records,
    (nation, level): (u16, u8),
    team: u16,
    (id, kind): (u16, i16),
    individual: &IndividualTables,
) {
    crate::training_day::goal_lessons(records, individual, (nation, team), id, kind);
    if level < 6
        && let Some(name) = League::block_name(records, nation, level)
        && let Some(b) = records.block_mut(&name)
    {
        let at = crate::opponent::LEAGUE_FIELDS + 0x1a04;
        if b.get(at..at + 2).is_some_and(|f| f == [0, 0]) {
            b[at..at + 2].copy_from_slice(&id.to_le_bytes());
        }
    }
}

/// What a walked league match leaves on its clubs' men, as the
/// matchday's end books it after the fans (`FUN_007108d3`'s league
/// branch from `FUN_0069e937` on). Nothing here draws but the doping
/// control. The walk's graded pass wore the men who stood and gave a
/// sat-out step to the rest (`FUN_006f86e1`'s `FUN_006f8b3f` and
/// `FUN_006f8d88`), and those who stood leave the youth round
/// (`FUN_007471bd`); the goals its books name a taker for stand on him
/// ([`sim::post_match_books`]) with their lessons ([`book_scorer`]),
/// and its assists and saved big chances teach theirs
/// ([`crate::training_day::assist_lesson`],
/// [`crate::training_day::save_lesson`]). Then both teams' runs, the league's among them
/// (`FUN_0069e937` with 1); each side's fair-play points of the match
/// (`FUN_00745e29`) and both sides' mean grades into a human club's
/// matchday rows ([`human_matchday`]); each club's men booked
/// ([`book_men`], `FUN_00741aef` → `FUN_00744654`), its men into the
/// season's player lists ([`crate::player_rankings::after_match`]) and
/// its picked men tested (`FUN_005dae5f`, closing `FUN_00741aef`), home
/// first; each
/// club's count among the referees' favourites (`FUN_007466b2`); and
/// both squads marked for their next match (`FUN_00710893` →
/// `FUN_0062f609`, [`crate::europe_day::mark_for_next`]). The human
/// clubs' runs and the game's records (`FUN_007148f7`) wait with the
/// clubs' books; the computer's line-up for its next match
/// (`FUN_0042a76e`) follows its note of that match in the caller. The
/// scorers, home side first.
#[allow(clippy::too_many_arguments)]
fn settle_men(
    records: &mut Records,
    nation: u16,
    level: u8,
    (day, calendar): (usize, &Calendar),
    (home, away): (u16, u16),
    m: &sim::Match,
    individual: &IndividualTables,
    random: &mut Random,
    controls: &mut Vec<crate::doping_control::Control>,
) -> [Vec<u16>; 2] {
    let nat = u8::try_from(nation).unwrap_or(0);
    let clubs = [home, away];
    let goals = m.goals.map(|g| u8::try_from(g.max(0)).unwrap_or(u8::MAX));
    for (which, &team) in clubs.iter().enumerate() {
        let stood: Vec<u16> = sim::stood_men(m, which, records).into_iter().map(|(id, _)| id).collect();
        sim::sat_out_rest(records, (nat, team), &stood);
        for &id in &stood {
            crate::training_day::leave_youth_round(records, (nation, team), id);
        }
    }
    let mut scorers: [Vec<u16>; 2] = Default::default();
    for (which, &team) in clubs.iter().enumerate() {
        let side = &m.sides[which];
        let takers: Vec<(u16, i16)> =
            side.goal_book.iter().copied().take_while(|&(id, _)| id != 0).take(usize::from(goals[which])).collect();
        for taker in takers {
            scorers[which].push(taker.0);
            book_scorer(records, (nation, level), team, taker, individual);
        }
        // The original teaches at the event, behind the league gate of
        // `FUN_00740dc4` and `FUN_00741038`, which only this settlement
        // passes; a side's keeper book names the other club's keeper.
        for &id in side.assist_book.iter().take_while(|&&id| id != 0) {
            crate::training_day::assist_lesson(records, individual, (nation, team), id);
        }
        for &(id, _) in side.keeper_book.iter().take_while(|&&(id, _)| id != 0).filter(|&&(_, saved)| saved) {
            crate::training_day::save_lesson(records, individual, (nation, clubs[1 - which]), id);
        }
    }
    crate::europe_day::team_runs(records, (nat, home), goals[0], goals[1], true);
    crate::europe_day::team_runs(records, (nat, away), goals[1], goals[0], true);
    let cards = clubs.map(|team| cards(records, nation, team));
    let points = cards.map(|[yellow, second, red]| (red * 5 + second * 3 + yellow) as u8);
    for side in cards {
        crate::league_records::book_cards(records, (nation, level), side);
    }
    let means = [m.sides[0].grade_mean, m.sides[1].grade_mean];
    let at = m.kind as usize;
    human_matchday(records, (nation, home), at, [points[0], points[1]], means);
    human_matchday(records, (nation, away), at, [points[1].wrapping_add(0x80), points[0].wrapping_add(0x80)], [means[1], means[0]]);
    for (which, &team) in clubs.iter().enumerate() {
        book_men(records, nation, level, team, &m.sides[which]);
        crate::match_dates::book_career_goals(records, (nation, level), team);
        crate::player_rankings::after_match(records, (nation, level), team);
        if m.doping {
            let men: Vec<u16> = m.picked[which].iter().copied().filter(|&id| id != 0).collect();
            controls.extend(crate::doping_control::test(records, nation, team, &men, random));
        }
    }
    let reds = [m.sides[0].other_reds, m.sides[1].other_reds].map(i16::from);
    statistics::favour_by_referees(records, nation, level, home, reds[1] - reds[0]);
    statistics::favour_by_referees(records, nation, level, away, reds[0] - reds[1]);
    for team in clubs {
        crate::europe_day::mark_for_next(records, calendar, (nat, team), day);
    }
    scorers
}

/// The bits of a man's match (R+0x25b) the books read: he played, came
/// on, went off, was cautioned, sent off with a second yellow or
/// straight.
const PLAYED: u8 = 1;
const CAME_ON: u8 = 2;
const WENT_OFF: u8 = 4;
const CAUTIONED: u8 = 8;
const SECOND_YELLOW: u8 = 0x10;
const STRAIGHT_RED: u8 = 0x20;
/// The country whose fair play counts a second yellow among the
/// yellows as well (`FUN_0067800a`).
const SECOND_YELLOW_COUNTS: u16 = 0x1c;

/// A club's cards of the match (`FUN_00745e29` over its men who played,
/// `FUN_00745eb2`): yellow, second yellow — in [`SECOND_YELLOW_COUNTS`]
/// one more yellow with it — and straight red. Its fair-play points
/// weigh them one, three and five.
pub(crate) fn cards(records: &Records, nation: u16, team: u16) -> crate::league_records::Cards {
    let squad = records.team(nation, team).map(|t| t.players()).unwrap_or_default();
    let (mut red, mut yellow, mut second) = (0i16, 0i16, 0i16);
    for bits in squad.iter().filter_map(|&id| records.player(id)).map(|p| p.match_bits()).filter(|b| b & PLAYED != 0) {
        if bits & SECOND_YELLOW != 0 {
            second += 1;
            if nation == SECOND_YELLOW_COUNTS {
                yellow += 1;
            }
        } else if bits & STRAIGHT_RED != 0 {
            red += 1;
        } else if bits & CAUTIONED != 0 {
            yellow += 1;
        }
    }
    [yellow, second, red]
}

/// A human club's rows of a league matchday in its extra block, at the
/// match's kind (its matchday from nought): the fair-play points, its
/// own and the other side's — the away club's with 0x80 — at +0xaa4
/// and +0xad2 (`FUN_00632310`, below the forty-fifth), and the mean
/// grades in tenths, its own and the other side's, at +0xb00 and +0xb2e
/// (`FUN_006324f6`, below the forty-sixth). A computer club keeps none.
fn human_matchday(records: &mut Records, (nation, team): (u16, u16), at: usize, points: [u8; 2], grades: [u8; 2]) {
    let Some(slot) = records.team(nation, team).map(|t| usize::from(t.human())).filter(|h| (1..=4).contains(h)) else {
        return;
    };
    let Some(x) = records.extras.get_mut(slot - 1) else { return };
    if at < 0x2d {
        x.put::<u8>(0xaa4 + at, points[0]);
        x.put::<u8>(0xad2 + at, points[1]);
    }
    if at < 0x2e {
        x.put::<u8>(0xb00 + at, grades[0]);
        x.put::<u8>(0xb2e + at, grades[1]);
    }
}

/// The straight red's ban in matches by its kind's low five bits
/// (`DAT_008a06b8`), and the countries that take six tenths of a ban
/// over four (`FUN_00674a06`) and lengthen a yellow's ban by the
/// matchdays played (`FUN_00746658`).
pub(crate) const RED_BANS: [u8; 32] = [0, 2, 2, 0, 4, 0, 0, 2, 2, 5, 10, 4, 2, 8, 4, 2, 4, 10, 10, 10, 2, 4, 8, 6, 6, 4, 2, 2, 1, 1, 1, 1];
pub(crate) const RED_BANS_SHORTER: [u16; 2] = [0x10, 0x3f];
const YELLOW_BANS_LONGER: [u16; 2] = [0x10, 0x39];
/// The league ban's kinds (its second byte, R+0x230): a second yellow's,
/// a yellow's, a straight red's; the first byte's 0x80 leaves a human
/// club's straight red its length to come, its low five bits the games.
const BAN_SECOND_YELLOW: u8 = 0x40;
const BAN_YELLOWS: u8 = 0x20;
const BAN_RED: u8 = 0x80;
const BAN_GAMES: u8 = 0x1f;
/// His straight reds (R+0x269, the object's +0x64).
const STRAIGHT_REDS: usize = 0x269;
/// The contract's term that lengthens it by a year at his twentieth
/// league match (`FUN_007073f6`), the bits of R+0x271 that bar it, and
/// the retiring byte's bit that does.
const TWENTY_GAMES_YEAR: u16 = 0x80;
const TWENTY_GAMES: u8 = 20;
const PICKS_STATE: u8 = 0xc0;
const RETIRING: u8 = 0x80;
/// Where a career station keeps the appearances there (+0xe of the
/// station at R+0x20, `FUN_00704c20`).
const STATIONS: usize = 0x20;
const STATION: usize = 0x14;
const STATION_GAMES: usize = 0xe;

/// Each man of a club's squad, in its order, after a league match
/// (`FUN_00744654` → `FUN_00744496`), his league ban as the club object
/// loads it ([`cards::league_ban_on_load`]). One who did not play
/// (`FUN_00744ec1`) serves a game of his league ban, counting a matchday
/// suspended (R+0x267), the ban and its day cleared once its games are
/// gone; his ban of weeks (R+0x22a) runs a week shorter, and his run of
/// matches (R+0x34e) ends. One who played counts the match among those
/// he stood (R+0x276), his league matches (R+0x253) and his run, among
/// his career's appearances in the league's slot ([`crate::merchandise::goals_slot`],
/// R+0x1a0) and at his career's last station (`FUN_00704c20`); among
/// those he came on in or went off in (R+0x254, R+0x255); and his card
/// (`FUN_00744bce`): a second yellow (R+0x22e) bans him a game; a
/// straight red (R+0x22d, and R+0x269) takes the ban its kind gave at
/// the sending-off (`FUN_00674a06`: [`RED_BANS`], six tenths past four in
/// [`RED_BANS_SHORTER`]), marked a red's with its day the games' weeks
/// ahead, a human club's length still to come; a yellow (R+0x22c) that
/// the country's rule makes the last ([`cards::league`]) bans him a game
/// — in [`YELLOW_BANS_LONGER`] three to the seventeenth matchday, two to
/// the thirtieth. At his twentieth league match a contract whose term
/// says so runs a year longer, where one year is left, no club waits
/// for him, his picks' state is not one and he is not retiring
/// (`FUN_007073f6`). One who played goes onto the club's list of the men
/// it fielded ([`crate::statistics::field`]). Seams: the humans' watched
/// men (`FUN_00418d23`, `DAT_00a4d118`), the country's all-time
/// appearances (`FUN_005db9b7`), the position
/// a human club's man learns (`FUN_00745281`, which may draw), the human
/// club's list of its men (`FUN_007441f4`, `FUN_00633384`) and its
/// trainer's record of the run (`FUN_006d586f`).
fn book_men(records: &mut Records, nation: u16, level: u8, team: u16, side: &sim::Side) {
    let Some(t) = records.team(nation, team) else { return };
    let human = t.humans() != [0, 0];
    let squad = t.players();
    let nat = u8::try_from(nation).unwrap_or(0);
    let slot = crate::merchandise::goals_slot(records, nat, level);
    let today = records.globals.day() as i16;
    let yellow_games = yellow_ban_games(records, nation, level);
    for id in squad {
        let Some(p) = records.player(id) else { continue };
        let last_yellow = cards::league(records, nation, level, p);
        let (mut ban, mut on) = cards::league_ban_on_load(records, p);
        let years = crate::free_agents::years_left(records, p);
        let red_kind = side.red_kinds.iter().find(|r| r.0 == id && id != 0).map(|r| r.1);
        let Some(p) = records.player_mut(id) else { continue };
        let bits = p.match_bits();
        if bits & PLAYED == 0 {
            if ban[0] != 0 {
                p.set_banned_matchdays(p.banned_matchdays().wrapping_add(1));
                if ban[0] & BAN_GAMES != 0 {
                    ban[0] -= 1;
                }
                if ban[0] & BAN_GAMES == 0 {
                    (ban, on) = ([0, 0], 0);
                }
            }
            if p.banned_weeks() > 0 {
                p.set_banned_weeks(p.banned_weeks() - 1);
            }
            p.set_matches_in_a_row(0);
        } else {
            p.set_matches_stood(p.matches_stood().wrapping_add(1));
            p.set_league_matches(p.league_matches().wrapping_add(1));
            p.set_matches_in_a_row(p.matches_in_a_row().wrapping_add(1));
            if slot < 8 {
                let mut games = p.career_appearances();
                games[slot] = games[slot].wrapping_add(1);
                p.set_career_appearances(games);
            }
            if p.career_count() > 0 {
                let at = STATIONS + usize::try_from(p.career_count() - 1).unwrap_or(0) * STATION + STATION_GAMES;
                p.put::<u16>(at, p.get::<u16>(at).wrapping_add(1));
            }
            let mut less = p.league_less();
            if bits & CAME_ON != 0 {
                less[0] = less[0].wrapping_add(1);
            }
            if bits & WENT_OFF != 0 {
                less[1] = less[1].wrapping_add(1);
            }
            p.set_league_less(less);
            let mut counted = p.league_cards();
            if bits & SECOND_YELLOW != 0 {
                counted[2] = counted[2].wrapping_add(1);
                ban = [1, BAN_SECOND_YELLOW];
            } else if bits & STRAIGHT_RED != 0 {
                if let Some(kind) = red_kind {
                    let mut games = RED_BANS[(kind & 0x1f) as usize];
                    if games > 4 && RED_BANS_SHORTER.contains(&nation) {
                        games = games * 6 / 10;
                    }
                    ban = [games, kind as u8 | BAN_RED];
                }
                counted[1] = counted[1].wrapping_add(1);
                p.put::<u8>(STRAIGHT_REDS, p.get::<u8>(STRAIGHT_REDS).wrapping_add(1));
                ban = [ban[0] & BAN_GAMES, ban[1] | BAN_RED];
                on = today.wrapping_add(i16::from(ban[0]) * 7);
                if human {
                    ban[0] |= 0x80;
                }
            } else if bits & CAUTIONED != 0 {
                counted[0] = counted[0].wrapping_add(1);
                if last_yellow {
                    ban = [yellow_games, ban[1] | BAN_YELLOWS];
                }
            }
            p.set_league_cards(counted);
            if p.league_matches() == TWENTY_GAMES
                && years == 1
                && p.terms() & TWENTY_GAMES_YEAR != 0
                && (p.picks() & PICKS_STATE) >> 6 != 1
                && p.next_club()[0] == 0
                && p.retiring() & RETIRING == 0
            {
                p.set_contract((p.contract() & 0xfff) + 1);
            }
        }
        p.set_league_ban(ban);
        p.set_sent_off_on(on);
        if bits & PLAYED != 0 {
            crate::statistics::field(records, (nation, team), id);
        }
    }
}

/// Whether the player stands fit and free for his club's match: no
/// injury (+0x228), no match still suspended (+0x229) and no known
/// number thereof (bit 7), no weeks of a ban (+0x22a), and not marked
/// suspended for the match (+0x26b bit 4).
fn available(records: &Records, id: u16) -> bool {
    records.player(id).is_some_and(|p| {
        p.injury_kind() == 0
            && p.suspension() & 0x3f == 0
            && p.banned_weeks() == 0
            && p.away_kind() & 0x10 == 0
    })
}

/// The eleven a side puts on the pitch when no formation stands: of the
/// players it lists, those fit and free — no injury (+0x228), no match
/// suspension (+0x229) or weeks of a ban (+0x22a), and not marked
/// suspended for the match (+0x26b bit 4) — the keeper first, the
/// strongest who names him one, and the ten strongest field players
/// beside him. The engine walk reads the manager's saved eleven instead
/// (`sim::saved_eleven`); this stands for the sides whose record lists
/// none, and for the fixture paths (`mark_match`, the cup ties), where
/// the original still picks from its own squads.
pub(crate) fn eleven(squad: &[u16], records: &Records) -> Vec<u16> {
    let strength = |id: u16| u32::from(records.player(id).map_or(0, |p| p.strength()));
    let mut fit: Vec<u16> = squad.iter().copied().filter(|&id| available(records, id)).collect();
    fit.sort_by_key(|&id| std::cmp::Reverse(strength(id)));
    let keeper = fit
        .iter()
        .copied()
        .find(|&id| records.player(id).is_some_and(|p| p.positions()[0] == world::GOALKEEPER));
    let mut eleven: Vec<u16> = keeper.into_iter().collect();
    eleven.extend(fit.iter().copied().filter(|&id| {
        id != keeper.unwrap_or(0)
            && records.player(id).is_some_and(|p| p.positions()[0] != world::GOALKEEPER)
    }));
    eleven.truncate(11);
    eleven
}

/// Which of the eleven scored a goal: drawn over their weights, or of
/// all of them alike when none of them weighs aught.
fn draw(weights: &[u32], random: &mut Random) -> Option<usize> {
    if weights.is_empty() {
        return None;
    }
    let total: u32 = weights.iter().sum();
    let cap = if total == 0 {
        u32::try_from(weights.len()).unwrap_or(1)
    } else {
        total
    };
    let mut draw = random.below(cap.max(1));
    if total == 0 {
        return Some((draw as usize).min(weights.len() - 1));
    }
    for (k, &w) in weights.iter().enumerate() {
        if draw < w {
            return Some(k);
        }
        draw -= w;
    }
    Some(weights.len() - 1)
}

/// How many the club's stadium holds (`0x1a48138[index]` +0x3c).
pub(crate) fn capacity(records: &Records, nation: u16, team: u16) -> i32 {
    records
        .team_index(nation, team)
        .and_then(|i| records.block(&format!("{STADIUM_AT:#x}[{i}]")))
        .map_or(0, |b| {
            b.get(CAPACITY..CAPACITY + 4).map_or(0, |c| i32::from_le_bytes(c.try_into().unwrap()))
        })
}

/// How many come to one of the club's home matches: the plan's attendance
/// with three in ten off to three in ten on, held up by its season-ticket
/// holders and capped by the stadium when it holds places. The original
/// draws its crowd over the plan too (`FUN_0078e5e6`, its clubs' fills a
/// little above and below the plan); the replica's luck rides a tenth to
/// two tenths about it.
pub(crate) fn attendance(team: &Team, capacity: i32, random: &mut Random) -> i32 {
    let plan = team.get::<i32>(PLAN_ATTENDANCE + CLUB_TO_TEAM);
    if plan <= 0 {
        return 0;
    }
    let season = team.get::<i32>(PLAN_SEASON_TICKETS + CLUB_TO_TEAM).max(0);
    let luck = 70 + i32::try_from(random.below(61)).unwrap_or(70);
    let a = plan.wrapping_mul(luck) / 100;
    let a = a.max(season);
    if capacity > 0 { a.min(capacity) } else { a }
}

/// How many goals one side scores past the other: its midfield and attack
/// over their goalkeeper and defenders — in tenths, GOAL_UNITS of the
/// difference being a goal, and the home side playing the stronger by
/// HOME_EDGE — with a luck from nought to nine lifting the count by half of
/// what it is beyond two, and sharing the goals over the halves by its
/// remainder in threes. Calibrated
/// on a save's played matchdays, which bring some two goals to a game.
pub(crate) fn goals(att: [i16; 4], hold: [i16; 4], edge: i32, random: &mut Random) -> (u8, u8) {
    let attack = i32::from(att[2]) + i32::from(att[3]);
    let defence = i32::from(hold[0]) + i32::from(hold[1]);
    let luck = random.below(10);
    let full =
        ((attack - defence + edge) / GOAL_UNITS + (i32::try_from(luck).unwrap_or(0) - 2) / 2)
            .clamp(0, 6) as u8;
    let half = (u32::from(full) * (luck % 3) / 2) as u8;
    (full, half)
}

#[cfg(test)]
mod supercup_tests {
    use super::*;

    /// The supercups played over their days from the original's new
    /// season (NewSeason000, the supercups set up): the day's row laid
    /// with the one tie and walked, so that Germany's tournament moves
    /// each winner on to the waiting seed and into the final, every tie
    /// decided; England's one final decided on its day; Italy's two legs
    /// stand open after the first and decided after the second; the
    /// human's calendar takes his club's scores, and the final's winner's
    /// trainer the title.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_supercups_are_played_on_their_days() {
        use a3_files::an3::Save;
        use crate::supercup::{FINAL_TIE, OBJECT, SIX, TIE, TIES};
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        crate::year::open_season(&mut records, &data.calendar);
        let mut random = Random::new(8);
        let object = |r: &Records, country: u16| -> Vec<u8> {
            let slot = r.countries.slot(usize::from(country));
            r.block(&format!("{OBJECT:#x}[{slot}]")).unwrap().to_vec()
        };
        let six = object(&records, 14);
        let titles: Vec<i16> = records.persons.iter().map(|p| p.get::<i16>(0x42)).collect();
        for day in [33, 34] {
            play_supercups(&mut records, &data, day, &mut random);
        }
        let b = object(&records, 14);
        for r in 0..2 {
            let (tie, next) = (TIES + r * TIE, TIES + (r + 2) * TIE);
            assert_eq!(b[tie + 0xc] & (CUP_RESULT | CUP_PLAYED), CUP_RESULT | CUP_PLAYED, "tie {r} decided");
            let w = usize::from(b[tie + 0xd]) * 4;
            assert_eq!(b[next..next + 4], b[tie + w..tie + w + 4], "tie {r}'s winner moves on");
            assert_eq!(b[next + 6..next + 8], six[SIX + 2 * r..SIX + 2 * r + 2], "against the seed {r}");
        }
        for day in [40, 41, 45] {
            play_supercups(&mut records, &data, day, &mut random);
        }
        let b = object(&records, 14);
        for r in 2..4 {
            let tie = TIES + r * TIE;
            assert_ne!(b[tie + 0xc] & CUP_PLAYED, 0, "tie {r} decided");
            let w = usize::from(b[tie + 0xd]) * 4;
            let side = FINAL_TIE + (r - 2) * 4;
            assert_eq!(b[side..side + 4], b[tie + w..tie + w + 4], "tie {r}'s winner in the final");
        }
        assert_ne!(b[FINAL_TIE + 0xc] & CUP_PLAYED, 0, "Germany's final decided");
        // Its winner's trainer counts the title.
        let w = FINAL_TIE + usize::from(b[FINAL_TIE + 0xd]) * 4;
        let winner = records.team(u16::from(b[w]), u16::from_le_bytes([b[w + 2], b[w + 3]])).unwrap();
        if winner.humans()[1] == 0 {
            let [mt, tr, _] = winner.staff();
            let id = usize::from(if tr != 0 { tr } else { mt });
            assert_eq!(records.persons[id].get::<i16>(0x42), titles[id] + 1, "the winner's trainer {id}");
        }
        // The final heads the list of finals, the year before it.
        let finals = statistics::league_cup_finals(&records, 14);
        assert_eq!(finals.first().map(|f| f.0), Some(records.globals.start_year() as i16));
        let lists = records.block(FINALS_BLOCK).unwrap();
        let slot = usize::from(records.countries.slot(14));
        let last = FINALS_AT + slot * FINALS_PER_SLOT + FINALS_PER_SLOT - FINAL_ENTRY;
        assert_eq!(lists[last + 2..last + FINAL_ENTRY], b[FINAL_TIE..FINAL_TIE + FINAL_ENTRY - 2]);
        let england = object(&records, 16);
        assert_ne!(england[FINAL_TIE + 0xc] & CUP_PLAYED, 0, "England's final decided");
        let italy = object(&records, 28);
        assert_eq!(italy[FINAL_TIE + 0xc] & (CUP_RESULT | CUP_PLAYED), CUP_RESULT, "Italy's first leg open");
        play_supercups(&mut records, &data, 55, &mut random);
        let italy = object(&records, 28);
        assert_ne!(italy[FINAL_TIE + 0xc] & CUP_PLAYED, 0, "Italy's second leg decides");
        // Union's days: every supercup day it played holds a score.
        let cal = &records.calendars[0];
        let played: Vec<usize> = (0..60)
            .filter(|&d| {
                let e = cal.entry(d);
                e[0] == YEAR_MATCH && u32::from_le_bytes([e[4], e[5], e[6], e[7]]) & 0x7f00_0000 == SUPERCUP_CODE
            })
            .collect();
        assert!(!played.is_empty());
        assert!(played.iter().all(|&d| cal.entry(d)[YEAR_FLAGS] & YEAR_RESULT != 0), "{played:?}");
    }

    /// England's league cup played over its days from the original's
    /// NewSeason000 (its first round drawn there): every round's ties
    /// decided, two legs where the calendar plays two, the 25 winners of
    /// the first round and the seven waiting met in the second's 16 ties,
    /// on to one final with its winner, the last drawn round following —
    /// and no career title in it: `FUN_0067e911` pays a cup kind its money
    /// and awards its kinds 0xb and 0xc only in the final of a tournament
    /// (kind 0xe), a national team's world's and European title.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_league_cup_is_played_on_its_days() {
        use a3_files::an3::Save;
        use crate::cup_draw::LEAGUE_CUP;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::new(9);
        let titles: Vec<[i16; 5]> = records
            .persons
            .iter()
            .map(|p| [0x3c, 0x3e, 0x40, 0x42, 0x44].map(|at| p.get::<i16>(at)))
            .collect();
        let row = data.calendar.row(ENGLAND, 0).unwrap();
        let days: Vec<usize> = (0..364).filter(|&d| data.calendar.entry(row, d) & 0x7f00_0000 == LEAGUE_CUP_CODE).collect();
        assert!(days.len() >= 8, "{days:?}");
        // England's clubs as the cup names them, by number: its teams
        // and the forty amateurs behind them, whose records carry no
        // country byte of England's.
        let booked = |records: &Records| -> i64 {
            (0..records.countries.team_count(usize::from(ENGLAND)).max(0) as u16 + 40)
                .filter_map(|n| records.team(ENGLAND, n))
                .map(|t| i64::from(t.get::<i32>(BOOKED_CUP + CLUB_TO_TEAM)))
                .sum()
        };
        let before = booked(&records);
        // The men's cup appearances in England's slot and the managers'
        // money before.
        let slot = usize::from(records.countries.slot(usize::from(ENGLAND)));
        let apps = |records: &Records| -> u32 {
            records.players.iter().map(|p| u32::from(p.career_cup_appearances()[slot])).sum()
        };
        let apps_before = apps(&records);
        let cash: Vec<i32> = records.managers.iter().map(|m| m.cash()).collect();
        let mut games = 0;
        for &d in &days {
            let was = booked(&records);
            let open = records.block(LEAGUE_CUP).map(<[u8]>::to_vec).unwrap();
            play_cups(&mut records, &data, d, &mut random);
            let now = records.block(LEAGUE_CUP).unwrap();
            let played: Vec<usize> = (0..now.len().saturating_sub(PAIRINGS) / PAIRING)
                .map(|q| PAIRINGS + q * PAIRING)
                .filter(|&at| now[at..at + 0xd] != open[at..at + 0xd] && now[at + 0xc] & CUP_RESULT != 0)
                .collect();
            games += played.len();
            // The final on its neutral ground books its gate on neither
            // club (`FUN_0078b26c`'s stage 7).
            let round = (data.calendar.entry(row, d) & 0x3f) as usize;
            if round != 0 && round < 6 {
                assert!(booked(&records) > was, "day {d} books its gates on the cup takings");
            } else if round == 6 {
                assert_eq!(booked(&records), was, "the final books nothing");
            }
        }
        assert!(booked(&records) > before);
        // The men who played stand in their cup appearances
        // (`FUN_00744a32` as at the cup), and no premium reaches a
        // manager: the league cup's `FUN_006ce00e` skips its premiums.
        assert!(games > 0);
        assert!(apps(&records) > apps_before, "{games} games");
        let now: Vec<i32> = records.managers.iter().map(|m| m.cash()).collect();
        assert_eq!(now, cash, "the league cup pays no premium");
        let b = records.block(LEAGUE_CUP).unwrap();
        let mode = usize::from(u16::from_le_bytes([b[4], b[5]]));
        for round in 1..=6 {
            let Some((start, count)) = cup_pairings(mode, round) else { continue };
            for q in start..start + count {
                let p = &b[PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING];
                assert!(p[0] != 0 && p[4] != 0, "round {round} tie {q} drawn");
                assert_ne!(p[0xc] & CUP_PLAYED, 0, "round {round} tie {q} decided");
            }
        }
        assert_eq!(cup_pairings(mode, 2).map(|r| r.1), Some(16));
        assert_eq!(b[0x28 - 0x20], 6, "the final the last drawn round");
        // No career title in it. The final stands decided; its winner's
        // trainer counts nothing, no person's counters of titles move over
        // the whole cup.
        let (start, _) = cup_pairings(mode, 6).unwrap();
        let p = &b[PAIRINGS + start * PAIRING..PAIRINGS + (start + 1) * PAIRING];
        assert_ne!(p[0xc] & CUP_PLAYED, 0, "the final decided");
        assert!(p[0xd] <= 1, "the final's winner one of its sides");
        for (was, pl) in titles.iter().zip(&records.persons) {
            let now = [0x3c, 0x3e, 0x40, 0x42, 0x44].map(|at| pl.get::<i16>(at));
            assert_eq!(now, *was, "the cup of this kind credits no career");
        }
    }
}

#[cfg(test)]
mod crowd_tests {
    use super::*;

    /// England's league cup crowds from A's day on rank in the international list alone:
    /// rows of English home grounds join it over the season's ties, the
    /// list stays descending, and England's league lists never move, as
    /// the family gate lets only the league's matches reach those.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn league_cup_crowds_rank_internationally_only() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::new(9);
        let row = data.calendar.row(ENGLAND, 0).unwrap();
        let leagues: Vec<Vec<statistics::Crowd>> = (0..4).map(|l| statistics::crowds(&records, ENGLAND, l)).collect();
        // An emptied international list, so every crowd ranks in.
        records.block_mut("0xaf723c").unwrap().fill(0);
        let today = usize::from(records.globals.day());
        for d in (today..364).filter(|&d| data.calendar.entry(row, d) & 0x7f00_0000 == LEAGUE_CUP_CODE) {
            play_cups(&mut records, &data, d, &mut random);
        }
        let after = statistics::international_crowds(&records);
        let atts: Vec<u32> = after.iter().map(|c| c.attendance).collect();
        let mut sorted = atts.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(atts, sorted, "the list stands descending");
        assert!(
            after.iter().all(|c| u16::from(c.home.0) == ENGLAND && c.attendance > 0),
            "the league cup's crowds fill it: {after:?}"
        );
        for (l, was) in leagues.iter().enumerate() {
            assert_eq!(&statistics::crowds(&records, ENGLAND, l as u8), was, "league {l} untouched");
        }
    }

    /// One league matchday's gates rank into both biggest-attendance
    /// lists: every gate better than the international list's weakest
    /// stands in it afterwards, the list keeps its descending order, and
    /// the league's own list carries the day's rows as well (the cup's
    /// do not reach it, per the family gate).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_matchdays_gates_rank_in_the_crowd_lists() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = League::of(&records, 14, 0).expect("Germany's first league");
        let homes: Vec<u16> = league.open_games().iter().map(|&(h, _, _)| league.team(h) as u16).collect();
        // Where each home club's next gate will stand among its gates.
        let held: Vec<(u16, usize)> = homes
            .iter()
            .map(|&t| (t, usize::from(records.team(14, t).unwrap().home_games())))
            .collect();
        let before = statistics::international_crowds(&records);
        let weakest = before.iter().rev().find(|c| c.attendance != 0).map_or(0, |c| c.attendance);
        let mut random = Random::new(7);
        let day = usize::from(records.globals.day());
        let data = crate::data::Data::load(&dir).unwrap();
        settle(&mut records, 14, 0, (day, &data.calendar), &data, None, &mut random, &mut Vec::new(), &mut Vec::new());
        let gates: Vec<i32> = held
            .iter()
            .map(|&(t, at)| records.team(14, t).unwrap().gates()[at])
            .collect();
        assert!(gates.iter().all(|&g| g > 0), "every home club booked a gate");
        let after = statistics::international_crowds(&records);
        let atts: Vec<u32> = after.iter().map(|c| c.attendance).collect();
        let mut sorted = atts.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(atts, sorted, "the list stands descending");
        for gate in gates.iter().filter(|&&g| u32::try_from(g).unwrap() > u32::try_from(weakest).unwrap()) {
            assert!(atts.contains(&(*gate as u32)), "the gate {gate} ranks in");
        }
        assert_eq!(
            after[0].attendance,
            before[0].attendance.max(gates.iter().copied().max().unwrap() as u32),
            "the top row is the best of the old list and the day"
        );
        let mine = statistics::crowds(&records, 14, 0);
        for gate in &gates {
            assert!(
                mine.iter().any(|c| i32::try_from(c.attendance).unwrap_or(0) == *gate
                    && c.home.1 >= 0 && homes.contains(&(c.home.1 as u16)))
                    || u32::try_from(*gate).unwrap() <= u32::try_from(weakest).unwrap(),
                "the league's list carries the day's gate {gate}"
            );
        }
    }
}
#[cfg(test)]
mod walked_cup_tests {
    use super::*;

    /// A walked cup game goes into its pairing as `FUN_006f0efd` and
    /// `FUN_006cc255` write it: a first leg stands alone with its
    /// winner nought, a single game that decides names the second side
    /// on a level or lost score, a first game a replay may follow decides
    /// only when it is not level, a second leg (its home the pairing's
    /// second side) decides on the sum and then the away goals, extra
    /// time's and penalties' bits riding along.
    #[test]
    fn the_walked_ties_write_their_pairing_as_the_original() {
        let game = |kind: u32, goals: [i16; 2], flags: u8| {
            let mut m = sim::Match::default();
            (m.kind, m.goals, m.flags) = (kind, goals, flags);
            m
        };
        let mut tie = [0u8; PAIRING];
        (tie[0], tie[4]) = (14, 14);
        settle_tie(&mut tie, &game(CUP_CODE | 0x0e01, [2, 1], sim::OVER));
        assert_eq!((tie[8], tie[9], tie[0xc], tie[0xd]), (2, 1, CUP_RESULT, 0));
        // 2:1 and 1:2 back, the second side's away goal deciding
        let mut back = tie;
        settle_tie(&mut back, &game(CUP_CODE | CUP_SECOND | CUP_DECIDES | 0x0e01, [2, 1], sim::OVER));
        assert_eq!((back[8], back[9], back[0xa], back[0xb]), (2, 1, 1, 2));
        assert_eq!((back[0xc], back[0xd]), (0x38, 1));
        let mut back = tie;
        settle_tie(&mut back, &game(CUP_CODE | CUP_SECOND | CUP_DECIDES | 0x0e01, [0, 1], sim::OVER | sim::EXTRA));
        assert_eq!((back[0xa], back[0xb], back[0xc], back[0xd]), (1, 0, 0x38 | CUP_EXTRA, 0));
        // a single game: level after the shootout's goals the second side
        let mut one = [0u8; PAIRING];
        settle_tie(&mut one, &game(CUP_CODE | CUP_DECIDES, [5, 4], sim::OVER | sim::EXTRA | sim::PENS));
        assert_eq!((one[0xc], one[0xd]), (CUP_RESULT | CUP_PLAYED | CUP_EXTRA | CUP_SHOOT, 0));
        settle_tie(&mut one, &game(CUP_CODE | CUP_DECIDES, [1, 1], sim::OVER));
        assert_eq!((one[0xc], one[0xd]), (CUP_RESULT | CUP_PLAYED, 1));
        // England's first game: a replay follows a level one
        settle_tie(&mut one, &game(CUP_CODE | CUP_REPLAYABLE, [1, 1], sim::OVER));
        assert_eq!((one[0xc], one[0xd]), (CUP_RESULT, 0));
        settle_tie(&mut one, &game(CUP_CODE | CUP_REPLAYABLE, [0, 2], sim::OVER));
        assert_eq!((one[0xc], one[0xd]), (CUP_RESULT | CUP_PLAYED, 1));
    }

    /// The cup's ties of a day go into the row as `FUN_006d0c6b` lists
    /// them: Germany's first round of A's season (day 59) in its every
    /// drawn pairing, home first, its kind the code's kept bits with the
    /// country's slot and the pairing's number, its stage 1 and its
    /// ground the home side's; walked in the row, each comes back with
    /// its gate booked on the cup takings and its pairing played.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_cup_day_lists_its_ties_into_the_walk() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        const GERMANY: u16 = 14;
        let row = data.calendar.row(GERMANY, 0).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(row, d) & 0x7f00_00ff == CUP_CODE | 1).unwrap();
        let code = data.calendar.entry(row, day);
        let (family, listed) = cup_listing(&records, &data.calendar, GERMANY, day).unwrap();
        assert_eq!(family, CUP_CODE);
        let slot = records.countries.slot(usize::from(GERMANY));
        let name = format!("{CUPS_AT:#x}[{slot}]");
        let mode = usize::from(records.block(&name).unwrap()[0x24 - 0x20]).min(5);
        let (start, count) = cup_pairings(mode, 1).unwrap();
        assert_eq!(listed.len(), count);
        let b = records.block(&name).unwrap().to_vec();
        for (k, m) in listed.iter().enumerate() {
            let p = &b[PAIRINGS + (start + k) * PAIRING..];
            assert_eq!(m.ids, [u16::from(p[0]), u16::from_le_bytes([p[2], p[3]]), u16::from(p[4]), u16::from_le_bytes([p[6], p[7]])]);
            assert_eq!(m.kind, (code & CUP_LISTED) + u32::from(slot) * 0x100 + (start + k) as u32);
            assert_eq!((m.stage, m.home_nation, m.home_id), (1, p[0], m.ids[1]));
        }
        let takings = |r: &Records| -> i64 {
            listed.iter().filter_map(|m| r.team(m.ids[0], m.ids[1])).map(|t| i64::from(t.get::<i32>(BOOKED_CUP + CLUB_TO_TEAM))).sum()
        };
        let before = takings(&records);
        play_cups(&mut records, &data, day, &mut Random::new(3));
        assert!(takings(&records) > before, "the gates booked");
        let b = records.block(&name).unwrap();
        for q in start..start + count {
            assert_ne!(b[PAIRINGS + q * PAIRING + 0xc] & CUP_PLAYED, 0, "tie {q} decided");
        }
    }
}

#[cfg(test)]
mod board_tests {
    use super::*;

    /// A cup tie won stands its human trainer one up with the board
    /// (`FUN_006cdb29` beside `FUN_006cebcd` in `FUN_006ce00e`): both
    /// clubs of Germany's first tie of the new season given the first
    /// manager as their trainer and the other ties' clubs none, the one
    /// that comes through raises his first swing of confidence by one.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_cup_tie_won_raises_the_trainers_standing() {
        use a3_files::an3::Save;
        const GERMANY: u16 = 14;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let row = data.calendar.row(GERMANY, 0).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(row, d) & 0x7f00_00ff == CUP_CODE | 1).unwrap();
        let (_, listed) = cup_listing(&records, &data.calendar, GERMANY, day).unwrap();
        for (t, m) in listed.iter().enumerate() {
            for k in 0..2 {
                let team = records.team_mut(m.ids[k * 2], m.ids[k * 2 + 1]).unwrap();
                let [_, manager] = team.humans();
                team.set_humans([u8::from(t == 0), manager]);
            }
        }
        let before = records.managers[0].confidence_swings();
        play_cups(&mut records, &data, day, &mut Random::new(3));
        let after = records.managers[0].confidence_swings();
        assert_eq!((after[0], after[1]), (before[0] + 1, before[1]));
    }

    /// A national cup tie counts in both kept clubs' histories
    /// (`FUN_00640754` in `FUN_006ce00e`, the object 0xa6d348 at +0x6e):
    /// Germany's first round of the new season played, each kept club of
    /// a tie gains one cup game, won, drawn (the shoot-out's) or lost by
    /// the goals the tie keeps, and no other club's history moves.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_cup_tie_counts_in_both_kept_clubs_histories() {
        use a3_files::an3::Save;
        const GERMANY: u16 = 14;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let row = data.calendar.row(GERMANY, 0).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(row, d) & 0x7f00_00ff == CUP_CODE | 1).unwrap();
        let (_, listed) = cup_listing(&records, &data.calendar, GERMANY, day).unwrap();
        let before = records.block("0xa6d348").unwrap().to_vec();
        play_cups(&mut records, &data, day, &mut Random::new(3));
        let after = records.block("0xa6d348").unwrap().to_vec();
        let name = format!("{CUPS_AT:#x}[{}]", records.countries.slot(usize::from(GERMANY)));
        let cup = records.block(&name).unwrap();
        let games = |h: &[u8], i: usize| -> [i16; 3] {
            std::array::from_fn(|k| i16::from_le_bytes([h[i * 0x80 + 0x6e + 2 * k], h[i * 0x80 + 0x6f + 2 * k]]))
        };
        let mut moved = std::collections::BTreeSet::new();
        let mut counted = 0;
        for m in &listed {
            let at = PAIRINGS + (m.kind & 0xff) as usize * PAIRING;
            let goals = [cup[at + 8], cup[at + 9]];
            for k in 0..2 {
                let (country, number) = (m.ids[2 * k], m.ids[2 * k + 1]);
                if !records.globals.played(country as i16)
                    || i32::from(number) >= i32::from(records.countries.team_count(usize::from(country)))
                {
                    continue;
                }
                let i = records.team_index(country, number).unwrap();
                let which = match goals[k].cmp(&goals[1 - k]) {
                    std::cmp::Ordering::Greater => 0,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Less => 2,
                };
                let mut want = games(&before, i);
                want[which] += 1;
                assert_eq!(games(&after, i), want, "club {country}/{number}'s cup games");
                moved.insert(i);
                counted += 1;
            }
        }
        assert!(counted >= 2, "kept clubs among the round's ties");
        // Other countries' cups may play the same day; only their cup
        // games may move.
        for i in (0..before.len() / 0x80).filter(|i| !moved.contains(i)) {
            let rest = |h: &[u8]| [&h[i * 0x80..i * 0x80 + 0x6e], &h[i * 0x80 + 0x74..(i + 1) * 0x80]].concat();
            assert_eq!(rest(&before), rest(&after), "club {i}'s history");
        }
        for n in 0..records.countries.team_count(usize::from(GERMANY)).max(0) as u16 {
            let i = records.team_index(GERMANY, n).unwrap();
            assert!(moved.contains(&i) || games(&before, i) == games(&after, i), "German club {n}'s cup games");
        }
    }

    /// England's first cup games, which a replay follows when level
    /// (0x100000), lack the code's "decides" (0x80000), so a club that
    /// wins one outright gets none of the round's pay (`FUN_006ce00e` at
    /// 0x6ce27f): its human trainer's standing stays, and so does the
    /// main sponsor's money, which no cup round extra joins.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn an_english_first_game_won_pays_nothing() {
        use a3_files::an3::Save;
        const SPONSOR_MONEY: usize = 0x2f4 + CLUB_TO_TEAM;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let row = data.calendar.row(ENGLAND, 0).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(row, d) & 0x7f30_0000 == CUP_CODE | CUP_REPLAYABLE).unwrap();
        assert_eq!(data.calendar.entry(row, day) & CUP_DECIDES, 0);
        let (_, listed) = cup_listing(&records, &data.calendar, ENGLAND, day).unwrap();
        let clubs: Vec<(u16, u16)> = listed.iter().flat_map(|m| [(m.ids[0], m.ids[1]), (m.ids[2], m.ids[3])]).collect();
        for &(country, number) in &clubs {
            let team = records.team_mut(country, number).unwrap();
            let [_, manager] = team.humans();
            team.set_humans([1, manager]);
        }
        let money = |r: &Records| -> Vec<i32> { clubs.iter().map(|&(c, n)| r.team(c, n).unwrap().get::<i32>(SPONSOR_MONEY)).collect() };
        let (before, swings) = (money(&records), records.managers[0].confidence_swings());
        play_cups(&mut records, &data, day, &mut Random::new(3));
        let slot = records.countries.slot(usize::from(ENGLAND));
        let b = records.block(&format!("{CUPS_AT:#x}[{slot}]")).unwrap();
        assert!((0..0x80).any(|q| b.get(PAIRINGS + q * PAIRING + 0xc).is_some_and(|f| f & CUP_PLAYED != 0)), "a first game won outright");
        assert_eq!(money(&records), before, "no sponsor's extra");
        assert_eq!(records.managers[0].confidence_swings(), swings, "no standing with the board");
    }
}

#[cfg(test)]
mod two_legs_tests {
    use super::*;

    /// Italy's cup over its first round's two days from the original's
    /// new season: the first leg leaves every tie standing open, the
    /// second, played at the other ground, decides each on the sum of
    /// the legs and then the away goals (`FUN_00677ed4`), and the winners
    /// are drawn into the next round.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_two_legged_cup_round_decides_on_the_sum() {
        use a3_files::an3::Save;
        const ITALY: u16 = 28;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::new(11);
        let row = data.calendar.row(ITALY, 0).unwrap();
        let days: Vec<usize> = (0..364)
            .filter(|&d| data.calendar.entry(row, d) & 0x7f00_00ff == CUP_CODE | 1)
            .collect();
        assert_eq!(days.len(), 2, "{days:?}");
        assert_ne!(data.calendar.entry(row, days[1]) & CUP_SECOND, 0);
        let slot = records.countries.slot(usize::from(ITALY));
        let name = format!("{CUPS_AT:#x}[{slot}]");
        let mode = usize::from(records.block(&name).unwrap()[0x24 - 0x20]).min(5);
        let (start, count) = cup_pairings(mode, 1).unwrap();
        let ties = |r: &Records| -> Vec<Vec<u8>> {
            let b = r.block(&name).unwrap();
            (start..start + count).map(|q| b[PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING].to_vec()).filter(|p| p[0] != 0).collect()
        };
        let drawn = ties(&records);
        assert!(!drawn.is_empty(), "the first round drawn");
        play_cups(&mut records, &data, days[0], &mut random);
        for p in ties(&records) {
            assert_eq!(p[0xc] & (CUP_RESULT | CUP_PLAYED | CUP_SECOND_PLAYED), CUP_RESULT, "the first leg only stands");
        }
        play_cups(&mut records, &data, days[1], &mut random);
        for p in ties(&records) {
            assert_eq!(p[0xc] & 0x38, 0x38, "the second leg decides");
            if p[0xc] & CUP_EXTRA != 0 {
                continue;
            }
            let (a, b) = (u16::from(p[8]) + u16::from(p[0xa]), u16::from(p[9]) + u16::from(p[0xb]));
            // Level on the sum: the away goals, B's in the first leg
            // against A's in the second.
            let b_wins = if a != b { b > a } else { p[9] > p[0xa] };
            assert_eq!(p[0xd], u8::from(b_wins), "{p:?}");
        }
        let b = records.block(&name).unwrap();
        assert_eq!(b[0x28 - 0x20], 2, "the second round drawn");
    }
}

#[cfg(test)]
mod listing_tests {
    use super::*;

    /// The week's end on A looks at day 69, its last day: eight leagues
    /// play then — the probe's eight draws of 9 or 10 that the traced
    /// original made at the load, before the turn's screen — each drawing
    /// its doping pair out of its teams' half, nothing else drawn; the
    /// turn's own day 63 lists no league match.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_week_end_lists_its_last_days_matches() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let records = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::from_state(12345, 67890);
        assert!(list_day(&records, &data.calendar, 63, &mut random).is_empty());
        let picks = list_day(&records, &data.calendar, 69, &mut random);
        let ranges: Vec<u32> = picks
            .iter()
            .map(|&((country, level), _)| (League::of(&records, country, level).unwrap().teams() / 2) as u32)
            .collect();
        assert_eq!(ranges.len(), 8);
        assert!(ranges.iter().all(|&n| n == 9 || n == 10), "{ranges:?}");
        let mut replay = Random::from_state(12345, 67890);
        for ((_, drawn), &n) in picks.iter().zip(&ranges) {
            assert_eq!(drawn, &vec![replay.below(n)]);
        }
        assert_eq!(random, replay);
    }

    /// Only a day whose list holds a match has the matchday's end behind
    /// it (`FUN_006da3a9` runs `FUN_00710839` when `FUN_0062a325` counts
    /// any): on A with England's fifth round decided, its replay day, no
    /// league playing, lists nothing, so no cup round is drawn anew; a
    /// tie left undecided would be listed, and a league day lists its
    /// games.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_replay_day_without_a_replay_lists_no_match() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let mut records = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let row = data.calendar.row(ENGLAND, 0).unwrap();
        let replay = data.calendar.entry(row, 288);
        assert_eq!((replay & 0x7f00_0000, replay & CUP_REPLAY, replay & 0x3f), (CUP_CODE, CUP_REPLAY, 5));
        let name = format!("{CUPS_AT:#x}[{}]", records.countries.slot(usize::from(ENGLAND)));
        let cup = records.block_mut(&name).unwrap();
        let (start, count) = cup_pairings(usize::from(cup[0x24 - 0x20]), 5).unwrap();
        for q in start..start + count {
            cup[PAIRINGS + q * PAIRING + 0xc] |= CUP_PLAYED;
        }
        cup[PAIRINGS + start * PAIRING + 0xc] &= !CUP_PLAYED;
        assert_eq!(cup_ties_listed(&records, &data.calendar, ENGLAND, 288), 1, "the tie undecided");
        records.block_mut(&name).unwrap()[PAIRINGS + start * PAIRING + 0xc] |= CUP_PLAYED;
        assert_eq!(cup_ties_listed(&records, &data.calendar, ENGLAND, 288), 0);
        let mut season = crate::load::season(&records, &data, Random::from_state(12345, 67890));
        for (day, listed) in [(288, false), (69, true)] {
            season.day = day;
            let picks = list_day(&records, &data.calendar, day, &mut season.random);
            assert_eq!(play_day(&mut records, &data, &mut season, &picks, Vec::new()).listed, listed, "day {day}");
        }
    }

    /// The doping control takes the pair the day's list marked: on A's
    /// human league, marking the human club's own pair tests the men the
    /// walk picked of his (dialog 41's control), marking the next pair
    /// leaves him alone, and a league off the list holds no control.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_control_takes_the_lists_pair() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let load = || Records::from_save(Save::read(&save).unwrap()).unwrap();
        let records = load();
        let data = crate::data::Data::load(&dir).unwrap();
        let (country, number) = statistics::human_clubs(&records)[0];
        let nation = u16::from(country);
        let level = records.team(nation, number as u16).unwrap().level();
        let league = League::of(&records, nation, level).unwrap();
        let games = league.open_games();
        let own = games
            .iter()
            .position(|&(h, a, _)| [h, a].iter().any(|&p| league.team(p) == number))
            .unwrap();
        let controlled = |picks: Option<&[u32]>| {
            let mut records = load();
            let mut controls = Vec::new();
            let mut random = Random::from_state(4711, 815);
            let mut row: Vec<sim::Match> = games
                .iter()
                .enumerate()
                .map(|(k, &(h, a, _))| {
                    let mut m = sim::Match::default();
                    m.ids = [nation, league.team(h) as u16, nation, league.team(a) as u16];
                    m.doping = picks.unwrap_or_default().contains(&(k as u32));
                    m
                })
                .collect();
            sim::ready_row(&mut row, &mut records, &data, &mut random);
            let walked = picks.map(|_| &row[..]);
            settle(&mut records, nation, level, (69, &data.calendar), &data, walked, &mut random, &mut controls, &mut Vec::new());
            controls.iter().map(|c| c.club).collect::<Vec<_>>()
        };
        assert_eq!(controlled(Some(&[own as u32])), [(country, number)]);
        assert!(controlled(Some(&[((own + 1) % games.len()) as u32])).is_empty());
        assert!(controlled(None).is_empty());
    }

    /// The day's listed league matches walk together and settle with the
    /// walk's goals: on A's next day of the human's league the row holds
    /// the league's open pairs in their order, the listing's doping mark
    /// on its pair, and once the walk and the minutes have played it the
    /// block's four bytes of each pair read the row's goals and half.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn league_days_take_their_goals_from_the_walk() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let mut records = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let (country, number) = statistics::human_clubs(&records)[0];
        let nation = u16::from(country);
        let level = records.team(nation, number as u16).unwrap().level();
        let league = League::of(&records, nation, level).unwrap();
        let games = league.open_games();
        let played = league.played();
        let pairs: Vec<[u16; 4]> =
            games.iter().map(|&(h, a, _)| [nation, league.team(h) as u16, nation, league.team(a) as u16]).collect();
        let at = data.calendar.row(nation, usize::from(level)).unwrap();
        let day =
            (usize::from(records.globals.day())..365).find(|&d| data.calendar.matchday(at, d) == Some(played + 1)).unwrap();
        let mut random = Random::from_state(4711, 815);
        let listed = list_day(&records, &data.calendar, day, &mut random);
        let picks = listed.iter().find(|(l, _)| *l == (nation, level)).map(|(_, p)| p.clone()).unwrap();
        let (mut row, spans, _) = walk_row(&records, &data.calendar, day, &listed, false);
        let span = spans.iter().find(|(l, _)| *l == (nation, level)).map(|(_, s)| s.clone()).unwrap();
        assert_eq!(span.len(), games.len());
        for (k, (m, ids)) in row[span.clone()].iter().zip(&pairs).enumerate() {
            assert_eq!(&m.ids, ids);
            assert_eq!((m.home_nation, m.home_id), (country, m.ids[1]));
            assert_eq!(m.doping, picks == [k as u32], "pair {k} against the pick {picks:?}");
        }
        sim::pre_match_walk(&mut row, &mut records, &data, &mut random);
        sim::play_matches(&mut row, true, Some(&mut records), None, Some(&data), &mut random);
        let walked = &row[span];
        let results: Vec<u8> =
            walked.iter().flat_map(|m| [m.goals[0] as u8, m.goals[1] as u8, m.half[0], m.half[1]]).collect();
        assert!(results.iter().any(|&g| g > 0), "the minutes scored: {results:?}");
        assert!(walked.iter().all(|m| m.half[0] as i16 <= m.goals[0] && m.half[1] as i16 <= m.goals[1]));
        // the walk's crowd leaned every match by its fans, mostly the home side's way
        assert!(walked.iter().all(|m| m.fans[0] > 0 && m.form == sim::crowd_lean(m.fans[0], m.fans[1])));
        assert!(walked.iter().any(|m| m.form < 0), "{:?}", walked.iter().map(|m| m.fans).collect::<Vec<_>>());
        settle(&mut records, nation, level, (day, &data.calendar), &data, Some(walked), &mut random, &mut Vec::new(), &mut Vec::new());
        let name = League::block_name(&records, nation, level).unwrap();
        let block = records.block(&name).unwrap();
        let written: Vec<u8> = games.iter().flat_map(|&(_, _, at)| block.get(at..at + 4).unwrap().to_vec()).collect();
        assert_eq!(written, results);
        assert_eq!(League::of(&records, nation, level).unwrap().played(), played + 1);
    }

    /// A walked league matchday books its men from the walk, drawing
    /// nothing for them: on A's next day of the human's league every man
    /// who played counts the match and his run, his matchday's strip
    /// holds his start and his grade, his yellow counts, one who sat out
    /// ends his run; every man stands marked for his club's next match;
    /// the league's runs move with the plain ones; and the human club's
    /// row of the matchday keeps both sides' mean grades. The only draws
    /// the settlement's own lines ask are the fans'.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_walked_league_day_books_its_men_from_the_walk() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let mut records = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let (country, number) = statistics::human_clubs(&records)[0];
        let nation = u16::from(country);
        let level = records.team(nation, number as u16).unwrap().level();
        let played = League::of(&records, nation, level).unwrap().played();
        let at = data.calendar.row(nation, usize::from(level)).unwrap();
        let day =
            (usize::from(records.globals.day())..365).find(|&d| data.calendar.matchday(at, d) == Some(played + 1)).unwrap();
        let mut random = Random::from_state(4711, 815);
        let listed = list_day(&records, &data.calendar, day, &mut random);
        let (mut row, spans, _) = walk_row(&records, &data.calendar, day, &listed, false);
        let span = spans.iter().find(|(l, _)| *l == (nation, level)).map(|(_, s)| s.clone()).unwrap();
        sim::pre_match_walk(&mut row, &mut records, &data, &mut random);
        sim::play_matches(&mut row, true, Some(&mut records), None, Some(&data), &mut random);
        let walked = &row[span];
        let clubs: Vec<u16> = walked.iter().flat_map(|m| [m.ids[1], m.ids[3]]).collect();
        let men: std::collections::HashMap<u16, (u8, u8, u8)> = clubs
            .iter()
            .flat_map(|&t| records.team(nation, t).unwrap().players())
            .map(|id| records.player(id).map(|p| (id, (p.league_matches(), p.matches_in_a_row(), p.league_cards()[0]))).unwrap())
            .collect();
        let runs: std::collections::HashMap<u16, [i16; 4]> = clubs
            .iter()
            .map(|&t| (t, [0x94c, 0x94e, 0x954, 0x956].map(|at| records.team(nation, t).unwrap().get::<i16>(at))))
            .collect();
        crate::random::record(true);
        settle(&mut records, nation, level, (day, &data.calendar), &data, Some(walked), &mut random, &mut Vec::new(), &mut Vec::new());
        let draws = crate::random::recorded();
        crate::random::record(false);
        let own: Vec<String> = draws
            .iter()
            .filter(|d| d.at.file().ends_with("matches.rs") && d.range != 21)
            .map(|d| format!("{} below {} at {}", d.result, d.range, d.at.line()))
            .collect();
        assert!(own.is_empty(), "the settlement drew for its men: {own:?}");
        let (mut stood, mut yellows, mut human) = (0, 0, false);
        for m in walked {
            for which in 0..2 {
                let team = m.ids[which * 2 + 1];
                let t = records.team(nation, team).unwrap();
                let kind = crate::year::next_match(&records, &data.calendar, t, day).map_or(0, |n| n.kind);
                for id in t.players() {
                    let ((matches, in_a_row, carded), new) = (men[&id], records.player(id).unwrap());
                    let bits = new.match_bits();
                    if bits & PLAYED != 0 {
                        stood += 1;
                        assert_eq!(new.league_matches(), matches + 1, "man {id}");
                        assert_eq!(new.matches_in_a_row(), in_a_row + 1, "man {id}");
                        let strip = new.matchdays()[m.kind as usize];
                        assert_ne!(strip & 0xc0, 0, "man {id}'s strip");
                        assert_eq!((strip >> 2) & 0xf, new.grade() & 0xf, "man {id}'s grade");
                        let yellow = u8::from(bits & (CAUTIONED | SECOND_YELLOW | STRAIGHT_RED) == CAUTIONED);
                        yellows += u32::from(yellow);
                        assert_eq!(new.league_cards()[0], carded + yellow, "man {id}'s yellows");
                    } else {
                        assert_eq!(new.league_matches(), matches, "man {id}");
                        assert_eq!(new.matches_in_a_row(), 0, "man {id}");
                    }
                    assert_eq!(new.suspension(), cards::next_match_mark(&records, kind, new), "man {id}'s mark");
                }
                let is = records.team(nation, team).unwrap();
                for (k, run) in [0x948, 0x94a, 0x950, 0x952].into_iter().enumerate() {
                    let league = is.get::<i16>(run + 4);
                    if is.get::<i16>(run) == 0 {
                        assert_eq!(league, 0, "run {run:#x} of {team}");
                    } else {
                        assert_eq!(league, runs[&team][k] + 1, "run {run:#x} of {team}");
                    }
                }
                if let Some(x) = usize::from(is.human()).checked_sub(1).map(|s| &records.extras[s]) {
                    human = true;
                    let at = m.kind as usize;
                    assert_ne!(m.sides[which].grade_mean, 0);
                    assert_eq!(x.get::<u8>(0xb00 + at), m.sides[which].grade_mean);
                    assert_eq!(x.get::<u8>(0xb2e + at), m.sides[1 - which].grade_mean);
                }
            }
        }
        assert!(stood >= 22 * walked.len(), "{stood} men played");
        assert!(yellows > 0, "no yellow among {stood}");
        assert!(human, "the human's club played");
    }

    /// The second half's first half week reckons the human's fans from
    /// his home gates: on A, two home games of 20 000 and 30 000 make
    /// ninety and a draw below 21 hundredths of 25 000, one draw; with no
    /// home game nothing is drawn nor set.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_second_half_takes_the_fans_from_the_gates() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let mut records = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let (country, number) = statistics::human_clubs(&records)[0];
        let team = records.team_mut(country.into(), number as u16).unwrap();
        team.put::<u8>(0x260, 2);
        team.put::<i32>(0x264, 20_000);
        team.put::<i32>(0x268, 30_000);
        let slot = usize::from(team.human()) - 1;
        let mut random = Random::from_state(4711, 815);
        let mut expected = random.clone();
        let r = expected.below(21) as i32;
        fans_from_gates(&mut records, &mut random);
        assert_eq!(records.extras[slot].get::<i32>(MERCHANDISE_FANS), (r + 90) * 25_000 / 100);
        assert_eq!(random, expected);
        records.team_mut(country.into(), number as u16).unwrap().put::<u8>(0x260, 0);
        records.extras[slot].put::<i32>(MERCHANDISE_FANS, 7);
        fans_from_gates(&mut records, &mut random);
        assert_eq!(records.extras[slot].get::<i32>(MERCHANDISE_FANS), 7);
        assert_eq!(random, expected);
    }
}
