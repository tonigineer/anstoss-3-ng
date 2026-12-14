//! The team meeting before a human club's match (dialog 390,
//! `CMannschaftsbesprechung`).
//!
//! The matches' walk posts event 0xc5 for each human club side of the
//! day's matches while the day's live flag is up (`FUN_006ef296`'s
//! kick-off loop, `FUN_006ef262`; a national side's 0xc6 is left out),
//! the home side first. The event (`CMyStartDialog::FUN_00654845`) clears
//! the club's chosen speech (+0x11e2) and opens the dialog when the
//! club's training flags plan a meeting before the match (+0xdf8's
//! 0x1000, [`crate::training::MEETING`]), the flag staying until a
//! training dialog clears it.
//!
//! The dialog lists the speeches of one of four kinds (`FUN_00513839`,
//! `DAT_008851b8`), each speech a record of `DAT_00884c90`: its words,
//! and whether a national side may hold it (+6 bit 0) and whether it
//! needs the league's first meeting of the two clubs this season behind
//! it (+6 bit 1, `FUN_0040d972` with the home side first). OK keeps the
//! chosen speech as the club's +0x11e2.

use crate::matches::Fixture;
use crate::records::Records;
use crate::season::Manager;
use crate::world::World;

/// Where a speech's words stand: the game's texts, or the event texts
/// (`texte/ereignis.saq`) for a record whose +8 has bit 31
/// (`FUN_005ef430` on the table at `0xa2fae8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    Text(u16),
    Event(u16),
}

/// The record's +6: a speech a national side does not hold, and one
/// that needs the two clubs' league meeting this season behind it.
const CLUB_ONLY: u8 = 1;
const AFTER_FIRST_LEG: u8 = 2;

/// The speeches, from 1 (`DAT_00884c90`, 0x18 bytes each): their words
/// (+8), the list's flags (+6) and how often one may stand in a season
/// (+0xf, laid by [`seed_uses`]).
pub const SPEECHES: [(Words, u8, u8); 54] = {
    let mut speeches = [(Words::Text(0), 0, 0); 54];
    let flags: [u8; 54] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 3, 1, //
        0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0,
    ];
    let uses: [u8; 54] = [
        3, 2, 2, 3, 2, 1, 2, 99, 99, 99, 99, 99, 99, 2, 1, 1, 2, 1, 1, 1, 1, 1, 1, 99, 2, 99, 1, 1, //
        1, 2, 3, 3, 3, 1, 1, 1, 1, 2, 99, 99, 1, 1, 1, 99, 5, 5, 99, 99, 99, 99, 3, 99, 99, 99,
    ];
    let mut k = 0;
    while k < 54 {
        // 3774 onwards for the first 43, the event texts 2046 onwards
        // for the rest.
        let words = if k < 43 { Words::Text(3774 + k as u16) } else { Words::Event(2046 + (k - 43) as u16) };
        speeches[k] = (words, flags[k], uses[k]);
        k += 1;
    }
    speeches
};

/// The uses a new season lays for the club's speeches, its slot 0 left
/// as it stands (`FUN_00515df1` on the open club's +0x11ee, the extras'
/// `meeting_uses`; the same function plans the first meeting).
pub fn seed_uses(extra: &mut crate::records::Extra) {
    let mut uses = extra.meeting_uses();
    for (k, &(_, _, times)) in SPEECHES.iter().enumerate() {
        uses[k + 1] = i16::from(times);
    }
    extra.set_meeting_uses(uses);
}

/// The four kinds the bar switches between — "Gegner", "Taktik",
/// "Kritik", "Motivation" — and their speeches in the list's order
/// (`DAT_008851b8`, a count and up to 22 speeches each).
pub const KINDS: [&[u8]; 4] = [
    &[1, 2, 3, 4, 5, 6, 7],
    &[8, 9, 10, 11, 12, 13, 14, 45, 46, 49, 50],
    &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 53],
    &[28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 47, 48, 51, 52, 54],
];

/// The national side's number.
const NATIONAL: i16 = 200;

/// The club's report of its meeting, the lines the alert 380 shows
/// (`FUN_00730316` on the table entry and `FUN_0043e3e2` into the
/// CAlert's text): the four of a speech whose uses are spent
/// (`DAT_00885270`, `FUN_0078a810(4)`), the four of one that does not
/// fit the match (`DAT_00885280`), the four of one that stands
/// (`DAT_00885290`), and the pair of a big one the manager's skill
/// gate failed (`DAT_008852a0`, `FUN_0078a810(2)`).
pub const NOTICE_WORN: [u16; 4] = [3828, 3829, 3830, 3831];
pub const NOTICE_NOT_FIT: [u16; 4] = [3832, 3833, 3834, 3835];
pub const NOTICE_FIT: [u16; 4] = [3824, 3825, 3826, 3827];
pub const NOTICE_FAILED: [u16; 2] = [3877, 3878];

/// One human club's meeting before its match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meeting {
    /// The manager, by his place among the season's managers.
    pub manager: usize,
    /// His club and the opponent, by country and number, and whether his
    /// club plays at home (the dialog's +0x17f8).
    pub club: (u8, i16),
    pub opponent: (u8, i16),
    pub home: bool,
    pub fixture: Fixture,
}

/// The day's meetings, before any match is played: one for each human
/// club side whose training plans one, in the order of the matches, the
/// home side first; none without the live flag.
pub fn due(records: &Records, world: &World, managers: &[Manager], day: usize, fixtures: &[([(u8, i16); 2], Fixture)]) -> Vec<Meeting> {
    if !crate::prematch::live(records, day) {
        return Vec::new();
    }
    let mut due = Vec::new();
    for &(sides, fixture) in fixtures {
        for (k, &club) in sides.iter().enumerate() {
            let Some(team) = u16::try_from(club.1).ok().and_then(|n| records.team(club.0.into(), n)) else { continue };
            // The event goes to the club's human (club +0x8a, the
            // record's first human byte).
            if club.1 == NATIONAL || team.humans()[0] == 0 || team.training_flags() & crate::training::MEETING == 0 {
                continue;
            }
            let key = world.slot_of(club.0.into()).zip(usize::try_from(club.1).ok());
            let Some(manager) = managers.iter().position(|m| m.club.is_some() && m.club == key) else { continue };
            due.push(Meeting { manager, club, opponent: sides[1 - k], home: k == 0, fixture });
        }
    }
    due
}

/// The speeches the list shows of a kind (`FUN_00513839`).
pub fn listed(records: &Records, calendar: &crate::calendar::Calendar, meeting: &Meeting, kind: usize) -> Vec<u8> {
    let team = |(country, number): (u8, i16)| records.team(country.into(), u16::try_from(number).ok()?);
    let (own, other) = (team(meeting.club), team(meeting.opponent));
    let (home, away) = if meeting.home { (own, other) } else { (other, own) };
    let met = || match (home, away) {
        (Some(home), Some(away)) => crate::opponent::first_leg(records, calendar, home, away).is_some(),
        _ => false,
    };
    let national = meeting.club.1 == NATIONAL;
    KINDS.get(kind).map_or(&[][..], |k| k)
        .iter()
        .copied()
        .filter(|&speech| {
            let flags = SPEECHES[usize::from(speech) - 1].1;
            if national {
                flags & CLUB_ONLY == 0
            } else {
                flags & AFTER_FIRST_LEG == 0 || met()
            }
        })
        .collect()
}

/// The club's chosen speech, 0 none (club +0x11e2, which the human's
/// extra data keeps).
pub fn keep(records: &mut Records, (country, number): (u8, i16), speech: i16) {
    let human = u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)).map_or(0, |t| usize::from(t.human()));
    if let Some(extra) = human.checked_sub(1).and_then(|k| records.extras.get_mut(k)) {
        extra.set_meeting_speech(speech);
    }
}

/// The meeting's effect at the kick-off of the match `m`'s side `which`
/// (`FUN_005141c9`, run after the pre-match walk has laid the sides):
/// the club's chosen speech stands when it fits the match and the club
/// has a use for it left — one use of the speech goes off whether or
/// not it fits; when it stands the side's strength goes to a hundred
/// and the side remembers the speech (its +0xf8, +0xf9, the record's
/// +0x154, +0x155).
///
/// The speech's case reads the match, the league's table at the round
/// (the archive's reckoning, [`crate::statistics::table`]), the club's
/// form and rank, its manager, squad and stadium, and the meeting's
/// own counters (the extras' `meeting_*` fields).
///
/// The return is the club's report of the meeting, one line drawn per
/// meeting from the alert 380's tables (the tail's `FUN_0078a810` and
/// [`NOTICE_WORN`]/[`NOTICE_NOT_FIT`]/[`NOTICE_FIT`]/[`NOTICE_FAILED`]):
/// nought where the prologue's bail left the club nothing to report.
/// The cycle's walk shows it as the NOTICE popup behind the day's
/// walk, before the match's own windows.
pub fn take_effect(records: &mut Records, data: &crate::data::Data, day: usize, m: &mut crate::sim::Match, which: usize, random: &mut crate::random::Random) -> u16 {
    let (c_own, n_own) = (m.ids[which * 2] as u8, i32::from(m.ids[which * 2 + 1] as i16));
    let (c_opp, n_opp) = (m.ids[(1 - which) * 2] as u8, i32::from(m.ids[(1 - which) * 2 + 1] as i16));
    let (slot, speech) = {
        let Some(own) = u16::try_from(n_own).ok().and_then(|n| records.team(u16::from(c_own), n)) else { return 0 };
        // The prologue: no speech, no human club (club +0x8a).
        if own.human() == 0 {
            return 0;
        }
        let slot = usize::from(own.human()) - 1;
        let Some(extra) = records.extras.get(slot) else { return 0 };
        let speech = extra.meeting_speech();
        if speech < 1 {
            return 0;
        }
        (slot, speech)
    };
    let Some(facts) = gather(records, data, day, m, which, c_own, n_own, c_opp, n_opp) else { return 0 };
    // A use of the speech stands only for the fresh one (club +0x11ee +
    // 2t, the extras' `meeting_uses`); it goes off whether the case
    // fits or not.
    let fresh = (1..0x37).contains(&speech) && records.extras.get(slot).is_some_and(|x| x.meeting_uses()[usize::try_from(speech).unwrap()] > 0);
    if fresh {
        if let Some(x) = records.extras.get_mut(slot) {
            let mut uses = x.meeting_uses();
            uses[usize::try_from(speech).unwrap()] -= 1;
            x.set_meeting_uses(uses);
        }
    }
    let mut fits = fresh && case(speech, &facts);
    // The tail: the club's report line, one `FUN_0078a810` draw per
    // meeting — spent or unfitting straight from its table, a big
    // fitting speech (past 0x1b) first past the manager's skill gate,
    // `below(100)` against his talking at his level times six plus
    // ten: failing it the speech does not stand and the report is the
    // failed one's line.
    let notice = if fresh {
        if fits {
            if speech > 0x1b {
                let roll = random.below(100);
                if ((facts.talk * 6 + 10) as u32) < roll {
                    fits = false;
                    NOTICE_FAILED[random.below(2) as usize]
                } else {
                    NOTICE_FIT[random.below(4) as usize]
                }
            } else {
                NOTICE_FIT[random.below(4) as usize]
            }
        } else {
            NOTICE_NOT_FIT[random.below(4) as usize]
        }
    } else {
        NOTICE_WORN[random.below(4) as usize]
    };
    if fresh && fits {
        let side = &mut m.sides[which];
        side.meeting = true;
        side.meeting_speech = i8::try_from(speech).unwrap_or(i8::MAX);
        side.strength = 100;
    }
    notice
}

/// The meeting's case of a standing speech: its reading of the match
/// and the club, the round's table and the meeting's counters. The
/// speech 1 to 54 answers its case `speech - 1`.
struct Facts {
    kind: u32,
    two_legs: bool,
    /// Whether the club's side is the match's home side (the original's
    /// `param_6` nought).
    home: bool,
    legs: [u8; 2],
    /// The sides' standing at the round (their +0xc6).
    owny: i32,
    oppd: i32,
    /// The league's round of the match, −1 outside the league matchdays
    /// below 0x3f; its matchdays, teams and the club's place in them.
    round: i32,
    total: i32,
    teams: i32,
    place_own: i32,
    place_opp: i32,
    /// The club's table row and the foe's (found by their numbers).
    own_idx: usize,
    /// The round's table, the archive's reckoning of the league.
    pts: Vec<i32>,
    gf: Vec<i32>,
    /// Whether the club is the national side (its number 200).
    national: bool,
    /// The meeting's own counters (the extras' words at club +0x11e4 …
    /// +0x11ec): the rising pair and their difference, the hopes'
    /// difference and the margin.
    rising: i16,
    rising_diff: i32,
    hopes_diff: i32,
    margin: i16,
    /// How many places the club lacks for the board's goal (team
    /// +0x135, [`crate::league::places_short`]).
    short: i32,
    /// The club's last results, three bits each (club +0xd8, the team's
    /// +0xfc).
    form: i16,
    /// The season's flags (team +0x110): promoted 4, champion 1.
    flags: u16,
    second: i16,
    contract: i16,
    confidence: i32,
    /// The side's style bits (its +0x2e), and the match's stage, crowd
    /// and the ground's seats, the two clubs' distance.
    style: u16,
    stage: i16,
    crowd: i32,
    seats: i32,
    distance: i32,
    opp_human: bool,
    same_nation: bool,
    /// The squad's counts: men one more yellow would suspend, men worth
    /// over 999, men hurt past seven days, men of discontent past one,
    /// and the goals in the last three played matchdays.
    suspended: usize,
    rich: usize,
    hurt: usize,
    unhappy: usize,
    goals3: i32,
    /// The booked chances of this matchday, the club's and the foe's
    /// (the extras' rows at +0x8b8, +0x8e6; nought past the 46 rows,
    /// where the original reads what stands behind them).
    chance_own: i32,
    chance_their: i32,
    /// The last league day with no cup or European tie ahead.
    last_day: bool,
    /// The manager's talking at his level, first of the row.
    talk: i16,
}

impl Facts {
    fn pts(&self, i: usize) -> i32 {
        self.pts.get(i).copied().unwrap_or(0)
    }
    fn gf(&self, i: usize) -> i32 {
        self.gf.get(i).copied().unwrap_or(0)
    }
    /// The club's form of the newest, middle and oldest match, three
    /// bits each: the code of the match `k` steps back.
    fn form_code(&self, k: u32) -> i32 {
        i32::from(self.form >> (3 * k) & 6)
    }
}

/// Gather what the case reads; none where the club's manager is out of
/// the season's list.
fn gather(
    records: &Records,
    data: &crate::data::Data,
    day: usize,
    m: &crate::sim::Match,
    which: usize,
    c_own: u8,
    n_own: i32,
    c_opp: u8,
    n_opp: i32,
) -> Option<Facts> {
    let own = u16::try_from(n_own).ok().and_then(|n| records.team(u16::from(c_own), n))?;
    let opp = u16::try_from(n_opp).ok().and_then(|n| records.team(u16::from(c_opp), n));
    let human = usize::from(own.human());
    let extra = records.extras.get(human - 1)?;
    let manager = records.managers.get(human - 1)?;
    let kind = m.kind;
    let round = if kind & 0x7f00_0000 < 0x3f { (kind & 0x3f) as i32 + 1 } else { -1 };
    let league = crate::opponent::League::of(records, own.country().into(), own.level());
    let rows = league.as_ref().map(|l| crate::statistics::table(records, l, crate::statistics::ALL)).unwrap_or_default();
    let total = league.as_ref().map_or(0, |l| i32::try_from(l.matchdays()).unwrap_or(i32::MAX));
    let own_idx = rows.iter().position(|r| i32::from(r.team) == n_own).unwrap_or(0);
    let goals3 = league.as_ref().map_or(0, |l| {
        let played = l.played();
        let place = usize::from(own.league_place());
        (played.saturating_sub(3)..played)
            .map(|md| match l.result(md + 1, place) {
                Some((home, _, Some((a, b)))) => i32::from(if home == place { a } else { b }),
                _ => 0,
            })
            .sum()
    });
    // The matchday's booked chances; past the rows the original reads
    // whatever stands behind them, nought here.
    let at = round - 1;
    let (chance_own, chance_their) = if (0..i32::from(crate::league_clubs::MATCHDAYS as u8)).contains(&at) {
        let at = usize::try_from(at).unwrap_or(0);
        (i32::from(extra.get::<u8>(crate::league_clubs::OWN_CHANCES + at)), i32::from(extra.get::<u8>(crate::league_clubs::THEIR_CHANCES + at)))
    } else {
        (0, 0)
    };
    let ground = records.team(u16::from(m.home_nation), m.home_id);
    let started = &m.sides[which].started;
    let squad = own.players();
    let (class, level, country) = ((kind & 0x3f) as u8, own.level(), own.country().into());
    Some(Facts {
        kind,
        two_legs: kind & 0x8000_0000 != 0,
        home: which == 0,
        legs: m.leg,
        owny: i32::from(m.sides[which].day[0]),
        oppd: i32::from(m.sides[1 - which].day[0]),
        round,
        total,
        teams: crate::league::teams(records, own.country(), own.level()),
        place_own: i32::from(own.league_place()),
        place_opp: opp.map_or(0, |o| i32::from(o.league_place())),
        own_idx,
        pts: rows.iter().map(|r| r.points).collect(),
        gf: rows.iter().map(|r| r.goals_for).collect(),
        national: n_own == i32::from(NATIONAL),
        rising: extra.rising(),
        rising_diff: i32::from(extra.rising()) - i32::from(extra.rising_prev()),
        hopes_diff: i32::from(extra.meeting_hopes()) - i32::from(extra.meeting_hopes_prev()),
        margin: extra.meeting_margin(),
        short: crate::league::places_short(records, &data.rules.league, own),
        form: own.get::<i16>(0xfc),
        flags: own.get::<u16>(0x110),
        second: manager.second_count(),
        contract: manager.contract_years(),
        confidence: crate::stock::confidence(records, human - 1),
        style: m.sides[which].style,
        stage: m.stage,
        crowd: m.crowd,
        seats: ground.map_or(0, |g| crate::tickets::stadium_places(records, g)),
        distance: opp.map_or(0, |o| crate::europe_day::distance(records, (own.country(), n_own as i16), (o.country(), n_opp as i16))),
        opp_human: opp.is_some_and(|o| o.human() != 0),
        same_nation: opp.is_some_and(|o| o.country() == own.country()),
        suspended: started
            .iter()
            .filter(|&&id| records.player(id).is_some_and(|p| crate::cards::before_match(records, country, level, class, p)))
            .count(),
        rich: squad.iter().filter(|&&id| records.player(id).is_some_and(|p| u32::from(p.salary()) > 999)).count(),
        hurt: squad.iter().filter(|&&id| records.player(id).is_some_and(|p| crate::load::days_to(&records.globals, p.injured_to()) > 7)).count(),
        unhappy: squad.iter().filter(|&&id| records.player(id).is_some_and(|p| crate::transfer_week::discontent(p) > 1)).count(),
        goals3,
        chance_own,
        chance_their,
        last_day: round == total && round != -1 && !crate::tickets::tie_ahead(records, own, &data.rules.forecast.tickets, &data.calendar, day),
        talk: manager.abilities()[usize::from(manager.level()).min(15)][0],
    })
}

/// Whether the speech fits this match, the switch's case `speech - 1`.
/// Arms the replica cannot answer yet stand for nought, named in the
/// comment; the table places count from the row the club stands in.
fn case(speech: i16, f: &Facts) -> bool {
    let pts = |i: i32| f.pts(usize::try_from(i).unwrap_or(usize::MAX));
    let gf = |i: i32| f.gf(usize::try_from(i).unwrap_or(usize::MAX));
    let leg = |k: usize| i32::from(f.legs[k]);
    let rem = f.total - f.round;
    let own = f.own_idx as i32;
    match speech {
        1 => f.oppd + 10 < f.owny,
        2 => f.oppd + 10 < f.owny && f.owny < f.oppd + 25 || f.two_legs && if f.home { leg(1) < leg(0) } else { leg(0) < leg(1) },
        3 => f.oppd + 20 < f.owny,
        4 => f.owny <= f.oppd + 10 && f.oppd - 10 <= f.owny,
        5 => f.owny < f.oppd - 20 || f.two_legs && if f.home { leg(0) + 2 < leg(1) } else { leg(1) + 2 < leg(0) },
        6 => f.owny < f.oppd - 20,
        7 => f.owny < f.oppd - 25 || f.two_legs && if f.home { leg(1) < leg(0) } else { leg(0) < leg(1) },
        8 => f.owny < f.oppd + 10 && f.style & 0x380 != 0,
        // The foes' unbeaten run (FUN_0074fea5 on the played list, not
        // ported) past ten.
        9 => false,
        10 => f.oppd + 20 < f.owny && f.rising < 2,
        // The two-leg arms read the legs' goals (match +0x08, +0x09).
        11 => if f.two_legs { if f.home { leg(1) > leg(0) } else { leg(1) < leg(0) } } else { !(f.round == -1 && f.kind & 0x8_0000 != 0) },
        12 => f.suspended > 1,
        13 => if f.national { f.rising_diff < 0 } else { f.form_code(0) == 2 && f.form_code(1) == 2 || f.kind & 0xff00_0000 == 0x0d00_0000 || f.kind & 0x8008_0000 == 0x0008_0000 },
        14 => f.oppd < f.owny + 5,
        15 => if f.national { f.rising_diff < 0 } else { f.second == 0 || f.form_code(0) == 2 && f.form_code(1) == 2 && f.form_code(2) == 2 },
        16 => if f.national { f.rising_diff < 0 } else { f.short > 0 && f.rising_diff < 0 },
        17 => if f.national { f.rising_diff < 0 } else { f.hopes_diff < 0 && f.margin < -10 },
        18 => if f.national { f.rising_diff < 0 } else { f.short > 0 && f.rising_diff < 0 && f.rich > 2 },
        19 => f.short > 3 && f.rising_diff < -2 && f.round > 5 && f.hurt < 5,
        20 => f.rising_diff < 0 && f.round > 0 && (pts(own) + rem * 3 < pts(f.teams - 2) || pts(f.teams - 1) + rem * 3 < pts(own) && pts(own) + rem * 3 < pts(5)),
        21 => f.round > 1 && f.confidence < 60 && f.teams <= f.place_own,
        22 => if f.national { f.rising_diff < 0 } else { f.confidence < 55 },
        23 => if f.national { f.rising_diff < 0 } else { f.round > 5 && f.rising_diff < -2 && f.short > 4 && f.confidence < 60 },
        24 => f.round > 0 && f.rising_diff < -2 && f.oppd < f.owny + 20 || f.two_legs && if f.home { leg(0) < leg(1) } else { leg(1) < leg(0) },
        25 => f.hopes_diff == -1 && f.short < 3,
        // The foes' rated strength and their striker's (FUN_0040dd10,
        // FUN_0040dd30 on the tactics matrix at club +0x1156, not laid
        // out here).
        26 => false,
        27 => f.rising_diff < -1 && f.margin > 0,
        28 => if f.national { f.unhappy > 5 } else { f.short > 0 && f.unhappy > 5 },
        29 => f.round > 9 && f.round <= f.total - 10 && f.rising_diff < 1 && f.teams - 4 <= f.place_own,
        30 => f.round > 10 && (pts(own) + 3 < pts(f.teams - 1) || f.round < f.total && pts(own) + 6 < pts(f.teams - 1)),
        31 => f.round > 1 && f.short < -3 && f.rising_diff < 0,
        // The original guards this and the next case on the length of
        // FUN_0077811c's twelve-name list, a positive here that is
        // never nought; the other's arm can never stand.
        32 => f.round > 1 && (f.place_own == 1 && f.pts(0) < f.pts(1) + rem * 3 || f.pts(0) <= f.pts(f.own_idx) + 3),
        33 => false,
        34 => if f.national { f.oppd + 10 < f.owny } else { f.seats <= f.crowd && f.short < 1 },
        35 => f.last_day && f.contract == 1 && f.oppd - 10 < f.owny,
        36 => f.last_day && f.contract == 1 && f.owny < f.oppd - 10,
        37 => f.flags & 4 != 0 && f.round > 0 && f.round < 11,
        38 => f.flags & 1 != 0,
        // The foes' tactics lean (FUN_0040dc10, not ported) past two
        // either way.
        39 | 40 => false,
        41 => f.same_nation && f.distance < 31,
        42 => f.opp_human,
        // Again the tactics matrix's rating (26 above).
        43 => false,
        44 => (f.kind & 0x7f00_0000 < 0x3f || f.kind & 0x7f00_0700 == 0x5000_0700 || f.kind & 0x7f00_0000 == 0x0800_0000)
            && f.round > 1 && f.place_own == 2 && f.place_opp == 1
            && (pts(own) + 3 == pts(0) && gf(0) <= gf(own) + 10 || pts(0) < pts(own) + 3),
        45 => f.goals3 < 4,
        // The original also writes five to an unidentified club field
        // (+0x54), of no use elsewhere ported.
        46 => true,
        47 | 48 => true,
        // The referee of the club's own nation (FUN_0063161e, not
        // ported).
        49 => false,
        50 => f.round > 0 && f.rising_diff > -1 && f.chance_own + 4 <= f.chance_their,
        51 => f.short > 3 && f.round > 4,
        // The other arms want the round 0x5c, beyond every round this
        // switch reads (the class's round is below 0x40).
        52 => f.stage == 7,
        // The original also cools the manager's unrest by ten
        // (FUN_0041857b, on the manager object's unmapped +0x138).
        53 => true,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_speech_stands_in_one_kind() {
        let mut seen = [0; 54];
        for kind in KINDS {
            for &s in kind {
                seen[usize::from(s) - 1] += 1;
            }
        }
        assert!(seen.iter().all(|&n| n == 1));
        assert_eq!(SPEECHES[42].0, Words::Text(3816));
        assert_eq!(SPEECHES[43].0, Words::Event(2046));
        assert_eq!(SPEECHES[25].1, CLUB_ONLY | AFTER_FIRST_LEG);
        assert_eq!((SPEECHES[0].2, SPEECHES[7].2, SPEECHES[44].2, SPEECHES[53].2), (3, 99, 5, 99));
    }

    /// The new season's uses: one per speech 1 to 54 from the table's
    /// byte, slot 0 as it stood.
    #[test]
    fn a_new_season_lays_the_speeches_uses() {
        let mut extra = crate::records::Extra::new(&[0; crate::records::Extra::SIZE]).unwrap();
        extra.set_meeting_uses([7; 55]);
        seed_uses(&mut extra);
        let uses = extra.meeting_uses();
        assert_eq!(uses[0], 7, "its own slot stays");
        assert_eq!((uses[1], uses[8], uses[14], uses[26], uses[45], uses[54]), (3, 99, 2, 99, 5, 99));
        assert!(uses[1..].iter().all(|&u| u > 0), "a speech spent to nought stands again");
    }
}
