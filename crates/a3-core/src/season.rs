//! A season of the game: how the first one is calculated from a new game's
//! setup, and what its screens show.
//!
//! The game does not play an earlier season to start from. Squads, money and
//! fixture lists come from the data files (see [`crate::world`]), the
//! matchdays from the game's calendar (see [`crate::calendar`]); what the
//! calculation adds for the managers' first screens is their board's
//! confidence and every club's next match.

use std::collections::BTreeMap;
use std::io;

use chrono::NaiveDate;

use a3_files::exe::Exe;

use crate::calendar::{self, Calendar};
use crate::duties;
use crate::jobs::Offer;
use crate::lineup::{self, FIELD, FULL_MORALE, Lineup, NEUTRAL_MOOD, Tables};
use crate::random::Random;
use crate::world::{Player, World};

/// A new manager's board starts at 65 to 68 %, plus half the level and three
/// times what the club's file says of its board, up to 100 %.
const CONFIDENCE_BASE: i32 = 65;
const CONFIDENCE_LUCK: u32 = 4;
const CONFIDENCE_PER_BOARD: i32 = 3;
const CONFIDENCE_MAX: i32 = 100;
/// At the start of a season the board warms up: by 10 below 70 %, by 5
/// below 90 %.
const SEASON_WARM_UP: [(i32, i32); 2] = [(70, 10), (90, 5)];
/// Where the game keeps its tables of season goals: by league size (from 10
/// clubs, two by two) and expected rank; one step harder and easier for
/// every goal; a job offer's goal from the club's, for a top league and
/// below; and the amounts of a job offer.
const CLUB_GOALS_AT: u32 = 0x8ac860;
const GOAL_RANKS: usize = 24;
const LEAGUE_SIZES: usize = 8;
const HARDER_AT: u32 = 0x8ac9e0;
const PLACE_CLASSES_AT: u32 = 0x8ac920;
const EASIER_AT: u32 = 0x8ac9ec;
const OFFER_GOALS_AT: u32 = 0x8ac9f8;
pub const GOALS: usize = 12;
const AMOUNTS_AT: [u32; 4] = [0x8abb10, 0x8abb28, 0x8abb40, 0x8abb58];
/// Season tickets a club of each league can sell, before its fans count:
/// the first entry of every country slot's leagues, and the numbers.
const TICKET_START_AT: u32 = 0x89dd50;
const TICKET_BASES_AT: u32 = 0x8a0248;
const TICKET_BASES: usize = 24;
/// The phrases a club's name goes into, `v1` to `v20` in the game's texts:
/// a text id for each of the four kinds of article and one for clubs of no
/// kind, 0 for the bare name.
const CLUB_PHRASES_AT: u32 = 0x8a8af0;
pub const CLUB_PHRASES: usize = 20;
pub const ARTICLES: usize = 5;
/// Where crest files get the letters for their nation, by nation code.
const CREST_CODES_AT: u32 = 0x8a4af8;
const NATIONS: usize = 117;
/// The menu bar's symbols: where each starts, its tooltip's text id, and
/// whether a manager without a club finds it greyed out.
const BAR_SYMBOLS_AT: u32 = 0x8a364c;
const BAR_TIPS_AT: u32 = 0x8a3560;
const BAR_WITHOUT_CLUB_AT: u32 = 0x8a3600;
pub const BAR_SYMBOLS: usize = 19;
/// The national bar's (`CLeisteNat`, `FUN_0068458b`): where each of its
/// nine symbols starts, its tooltip's text id, and the code it sends.
const NATIONAL_BAR_SYMBOLS_AT: u32 = 0x8a3760;
const NATIONAL_BAR_TIPS_AT: u32 = 0x8a3718;
const NATIONAL_BAR_CODES_AT: u32 = 0x8a3798;
/// The symbols the national bar switches off before a match
/// (`FUN_00683e66`'s copy of 0x8a373c, which `FUN_0068458b` makes when
/// its line-up opens in that turn): the options'.
const NATIONAL_BAR_OFF_AT: u32 = 0x8a373c;
pub const NATIONAL_BAR_SYMBOLS: usize = 9;
/// The key a national team stands under among the season's clubs, its
/// nation beside it: no country slot of the world.
pub const NATIONAL_SLOT: usize = usize::MAX;
/// A training camp's conditions as a manager takes a club: in the middle
/// (`FUN_0074d622`, the plan's reset `FUN_006fd390` calls); nought
/// before (`FUN_006a3b61`).
const CAMP_RULE: u8 = 2;
/// Season goals by number: 0 the championship … 10 staying up.
const PROMOTED_GOAL: usize = 10;
/// A club whose board is not loyal (5) aims one step higher with a chance
/// of 17 in 102 for every step it is short of 6.
const AMBITION: u32 = 17;
const AMBITION_DIE: u32 = 102;
/// How last season ended, in a club's file.
const LAST_SEASON_RESULT: i64 = 7;
pub const PROMOTED: i64 = 4;
pub const CHAMPION: i64 = 1;

/// The game's rules that live in tables of the executable.
pub struct Rules {
    club_goals: Vec<Vec<u8>>,
    /// The class a place reaches, by league size as the goals' table
    /// (`DAT_008ac920`).
    place_classes: Vec<Vec<u8>>,
    pub harder: Vec<u8>,
    pub easier: Vec<u8>,
    /// For a top league and below.
    pub offer_goals: [Vec<u16>; 2],
    /// For salary, point bonus, cup round and title, by class: base, step and
    /// count of steps.
    pub amounts: [Vec<[u16; 3]>; 4],
    ticket_start: Vec<u16>,
    ticket_bases: Vec<u16>,
    /// The letters of a nation's crest files.
    crest_codes: Vec<String>,
    pub club_phrases: Vec<u32>,
    /// The pitch: formations, positions and what players count for on them.
    pub pitch: Tables,
    /// The menu bar: where each symbol starts, its tooltip, and which ones a
    /// manager without a club cannot use.
    pub bar_symbols: Vec<u16>,
    pub bar_tips: Vec<u32>,
    pub bar_without_club: Vec<bool>,
    /// The national bar: where each symbol starts, its tooltip, its code.
    pub national_bar_symbols: Vec<u16>,
    pub national_bar_tips: Vec<u32>,
    pub national_bar_codes: Vec<u32>,
    /// Which of its symbols are off in the turn before a match.
    pub national_bar_off: Vec<bool>,
    /// What players are worth.
    pub value: crate::value::ValueTables,
    /// What the screens call a player's things.
    pub words: crate::words::Words,
    /// Bonuses and fines.
    pub discipline: crate::discipline::DisciplineTables,
    /// The share market's slider scale and the colours of its rows.
    pub market: crate::market::MarketTables,
    /// The betting office's stake scale.
    pub betting: crate::betting::BettingTables,
    /// Injuries: which allow an injection.
    pub medical: crate::medical::MedicalTables,
    /// The tactics screen's states and its special win bonus.
    pub tactics: crate::tactics::TacticsTables,
    /// The training's units, words and knowledge.
    pub training: crate::training::TrainingTables,
    /// The individual training's difficulties and intensities.
    pub individual: crate::individual::IndividualTables,
    /// The computer clubs' own weekly training plans.
    pub computer_training: crate::computer_training::Tables,
    /// The year calendar's kinds, events, parties and camps' places.
    pub year: crate::year::YearTables,
    /// The forecasts' months left and perimeter advertising.
    pub forecast: crate::forecast::ForecastTables,
    /// What players ask and make of their contracts.
    pub contract: crate::contract::ContractTables,
    /// What a new game's first season opens its played clubs' men with.
    pub first_season: crate::first_season::Tables,
    /// Alerts the game writes itself, not from its texts: by where they
    /// are in the program.
    pub messages: std::collections::HashMap<u32, String>,
    /// The leagues: the goal class a place reaches.
    pub league: crate::league::LeagueTables,
    /// The statistics archive's pages.
    pub statistics: crate::statistics::Pages,
    /// NORACSA's search: its combos' choices.
    pub noracsa: crate::noracsa::NoracsaTables,
    /// The dream stadiums.
    pub stadium: crate::stadium::StadiumTables,
    /// The kinds of merchandise a club may sell.
    pub merchandise: crate::merchandise::MerchandiseTables,
    /// The interview after the match: its facts' cases and its texts.
    pub interview: crate::interview::Tables,
    /// The nations' odds of calling a squad of their own, a byte per
    /// nation (`0x8a5770`, [`crate::internationals::week_calls`]).
    pub national_odds: Vec<u8>,
}

/// The nations' odds of a squad's call (`FUN_006bd31f`).
const NATIONAL_ODDS_AT: u32 = 0x8a5770;

impl Rules {
    pub fn load(exe: &Exe) -> io::Result<Self> {
        let goals = exe.bytes(CLUB_GOALS_AT, GOAL_RANKS * LEAGUE_SIZES)?;
        let offer_goals = exe.u16s(OFFER_GOALS_AT, 2 * GOALS)?;
        let amounts = AMOUNTS_AT
            .map(|at| exe.u16s(at, 12).map(|v| v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()));
        let [a, b, c, d] = amounts;
        let places = exe.bytes(PLACE_CLASSES_AT, GOAL_RANKS * LEAGUE_SIZES)?;
        Ok(Self {
            club_goals: goals.chunks(GOAL_RANKS).map(<[u8]>::to_vec).collect(),
            place_classes: places.chunks(GOAL_RANKS).map(<[u8]>::to_vec).collect(),
            harder: exe.bytes(HARDER_AT, GOALS)?.to_vec(),
            easier: exe.bytes(EASIER_AT, GOALS)?.to_vec(),
            offer_goals: [offer_goals[..GOALS].to_vec(), offer_goals[GOALS..].to_vec()],
            amounts: [a?, b?, c?, d?],
            ticket_start: exe.u16s(TICKET_START_AT, crate::world::SLOTS)?,
            ticket_bases: exe.u16s(TICKET_BASES_AT, TICKET_BASES)?,
            club_phrases: exe.u32s(CLUB_PHRASES_AT, CLUB_PHRASES * ARTICLES)?,
            crest_codes: exe
                .u32s(CREST_CODES_AT, NATIONS)?
                .into_iter()
                .map(|pointer| exe.text_at(pointer).unwrap_or_default())
                .collect(),
            pitch: Tables::load(exe)?,
            bar_symbols: exe.u16s(BAR_SYMBOLS_AT, BAR_SYMBOLS)?,
            bar_tips: exe.u32s(BAR_TIPS_AT, BAR_SYMBOLS)?,
            bar_without_club: exe
                .u32s(BAR_WITHOUT_CLUB_AT, BAR_SYMBOLS)?
                .into_iter()
                .map(|off| off != 0)
                .collect(),
            national_bar_symbols: exe.u16s(NATIONAL_BAR_SYMBOLS_AT, NATIONAL_BAR_SYMBOLS)?,
            national_bar_tips: exe.u32s(NATIONAL_BAR_TIPS_AT, NATIONAL_BAR_SYMBOLS)?,
            national_bar_codes: exe.u32s(NATIONAL_BAR_CODES_AT, NATIONAL_BAR_SYMBOLS)?,
            national_bar_off: exe
                .u32s(NATIONAL_BAR_OFF_AT, NATIONAL_BAR_SYMBOLS)?
                .into_iter()
                .map(|off| off != 0)
                .collect(),
            value: crate::value::ValueTables::load(exe)?,
            first_season: crate::first_season::Tables::load(exe)?,
            words: crate::words::Words::load(exe)?,
            discipline: crate::discipline::DisciplineTables::load(exe)?,
            market: crate::market::MarketTables::load(exe)?,
            betting: crate::betting::BettingTables::load(exe)?,
            medical: crate::medical::MedicalTables::load(exe)?,
            tactics: crate::tactics::TacticsTables::load(exe)?,
            training: crate::training::TrainingTables::load(exe)?,
            individual: crate::individual::IndividualTables::load(exe)?,
            computer_training: crate::computer_training::Tables::load(exe)?,
            year: crate::year::YearTables::load(exe)?,
            forecast: crate::forecast::ForecastTables::load(exe)?,
            contract: crate::contract::ContractTables::load(exe)?,
            league: crate::league::LeagueTables::load(exe)?,
            statistics: crate::statistics::Pages::load(exe)?,
            noracsa: crate::noracsa::NoracsaTables::load(exe)?,
            stadium: crate::stadium::StadiumTables::load(exe)?,
            merchandise: crate::merchandise::MerchandiseTables::load(exe)?,
            interview: crate::interview::Tables::load(exe)?,
            national_odds: exe.bytes(NATIONAL_ODDS_AT, 0x80)?.to_vec(),
            messages: crate::youth::MESSAGES
                .into_iter()
                .map(|at| (at, exe.text_at(at).unwrap_or_default()))
                .collect(),
        })
    }

    /// A club's crest, a file of the installation: by the letters of its
    /// nation and its place in its country's file, counted from 1 — in a
    /// game, the place the save's records keep for the club; the bonus
    /// country's start with `bw_`.
    pub fn crest(
        &self,
        world: &World,
        records: Option<&crate::records::Records>,
        (slot, club): (usize, usize),
    ) -> Option<String> {
        let nation = world.country(slot)?.nation;
        let code = self.crest_codes.get(usize::from(nation)).filter(|c| !c.is_empty())?;
        let prefix = if slot == crate::world::BONUS_SLOT { "bw" } else { "vw" };
        let kept = records.and_then(|r| r.countries.crest(usize::from(nation), club));
        let file = kept.map_or(club, usize::from);
        Some(format!("Data.a3/Wappen/{prefix}_{code}{}.bmp", file + 1))
    }

    /// How many season tickets a club of a country slot's league sells at
    /// most, before its fans count.
    fn ticket_base(&self, slot: usize, league: usize) -> i64 {
        let start = self.ticket_start.get(slot).map_or(0, |&s| usize::from(s));
        self.ticket_bases.get(start + league).map_or(100, |&b| i64::from(b))
    }

    /// What the board expects of a club for a new season and what it asks
    /// (`FUN_00772bee`, team +0x135 and +0x136): by its league's size and
    /// its squad's rank there the goal of the table, through the goals of
    /// its league's kind (`FUN_00775cb7`: a top league's or a lower one's,
    /// 4 for 2 at a club with amateurs), a club just promoted 10; the board
    /// asks one step harder by chance, the more the less it is content —
    /// (6 − its byte) × 17 in 102.
    pub fn season_goals(&self, size: usize, rank: usize, promoted: bool, board: i32, top: bool, linked: bool, random: &mut Random) -> (u8, u8) {
        let goal = |g: i32| -> u8 {
            if g > (GOALS - 1) as i32 {
                return (GOALS - 1) as u8;
            }
            let g = g.max(0) as usize;
            let v = self.offer_goals[usize::from(!top)].get(g).copied().unwrap_or(0);
            (if linked && v == 2 { 4 } else { v }) as u8
        };
        let row = (size / 2).saturating_sub(5).min(self.club_goals.len() - 1);
        let expected = if promoted {
            PROMOTED_GOAL as u8
        } else {
            goal(i32::from(self.club_goals[row][rank.min(GOAL_RANKS - 1)]))
        };
        let mut asked = expected;
        if (random.below(AMBITION_DIE) as i32) < (6 - board) * AMBITION as i32 {
            asked = goal(i32::from(self.harder.get(usize::from(expected)).map_or(0, |&h| h as i8)));
        }
        (expected, asked)
    }

    /// How far a club's final place went past its goal, in places
    /// (`FUN_00775fd7`): beyond it the places it could have lost and still
    /// reached it (`FUN_00775e0a`), short of it the places it lacked,
    /// negated (`FUN_00775d3c`), by the class each place reaches in a
    /// league of its size.
    pub fn goal_verdict(&self, size: i32, place: i32, goal: i32) -> i32 {
        if place < 1 || size < place {
            return 0;
        }
        let row = ((size - 10) / 2).clamp(0, 7) as usize;
        let class = |k: i32| i32::from(self.place_classes[row].get(k as usize).copied().unwrap_or(0));
        if class(place - 1) < goal {
            let mut k = place;
            while k < size && class(k) < goal {
                k += 1;
            }
            let beat = k - place;
            if beat >= 1 {
                return beat;
            }
        }
        if goal < class(place - 1) {
            let mut k = place - 2;
            while k >= 0 && goal < class(k) {
                k -= 1;
            }
            return -(place - k - 1);
        }
        0
    }

    /// A club's own goal for the season, from how big its league is and
    /// where its squad ranks in it.
    fn club_goal(
        &self,
        size: usize,
        rank: usize,
        last_season: i64,
        board: i64,
        random: &mut Random,
    ) -> usize {
        let row = (size / 2).saturating_sub(5).min(self.club_goals.len() - 1);
        let mut goal = usize::from(self.club_goals[row][rank.min(GOAL_RANKS - 1)]);
        if last_season & LAST_SEASON_RESULT == PROMOTED {
            goal = PROMOTED_GOAL;
        }
        let short = (6 - board).max(0) as u32;
        if random.below(AMBITION_DIE) < AMBITION * short {
            goal = usize::from(self.harder[goal.min(GOALS - 1)]);
        }
        goal
    }
}

/// Every played club's verdict on its season at the season's end (team
/// +0x137, `FUN_006b44cb`'s `FUN_00775fd7`): its final place (+0x132)
/// against the goal its board asked (+0x136) in a league of its size — a
/// club below the sixth level counted as of 18.
pub fn close_goals(records: &mut crate::records::Records, rules: &Rules) {
    const VERDICT_AT: usize = 0x137;
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let Some(team) = records.team(country, number) else { continue };
            let verdict = club_verdict(records, rules, team);
            if let Some(team) = records.team_mut(country, number) {
                team.put::<i8>(VERDICT_AT, verdict as i8);
            }
        }
    }
}

/// How far a club stands past its season's goal, in places
/// (`FUN_00775fd7` over `FUN_00692a88`): its place (+0x132) against the
/// goal its board asked (+0x136) in a league of its size, a club below
/// the sixth level counted as of 18 ([`Rules::goal_verdict`]).
pub(crate) fn club_verdict(records: &crate::records::Records, rules: &Rules, team: &crate::records::Team) -> i32 {
    const PLACE_AT: usize = 0x132;
    const GOAL_AT: usize = 0x136;
    let level = team.level();
    let size = if level < 6 {
        crate::opponent::League::of(records, u16::from(team.country()), level).map_or(0, |l| l.teams() as i32)
    } else {
        18
    };
    rules.goal_verdict(size, i32::from(team.get::<u8>(PLACE_AT)), i32::from(team.get::<i8>(GOAL_AT)))
}

/// The board's goals of every played club for the new season, by its
/// squad's rank ([`Rules::season_goals`]; a club in no league 1 and 1),
/// a human trainer's goal class taking the club's (manager +0x170).
pub fn open_goals(records: &mut crate::records::Records, rules: &Rules, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            open_club_goals(records, rules, (country, number), random);
        }
    }
}

/// One club's goals as [`open_goals`] sets them: `FUN_00772bee` past the
/// first season sets them right after the club's tactics (the draw in
/// 102 at 0x773354, after the one in 3 at 0x773213).
pub(crate) fn open_club_goals(records: &mut crate::records::Records, rules: &Rules, (country, number): (u16, u16), random: &mut Random) {
    const RANK_AT: usize = 0x130;
    const GOALS_AT: [usize; 2] = [0x135, 0x136];
    const FLAGS_AT: usize = 0x110;
    const PROMOTED_FLAG: u16 = 4;
    let Some(team) = records.team(country, number) else { return };
    let level = team.level();
    let goals = if level >= 10 {
        (1, 1)
    } else {
        let size = crate::opponent::League::of(records, country, level).map_or(24, |l| l.teams());
        rules.season_goals(
            size,
            usize::from(team.get::<u8>(RANK_AT)),
            team.get::<u16>(FLAGS_AT) & PROMOTED_FLAG != 0,
            i32::from(team.board()),
            level == 0,
            team.linked()[0] >= 0,
            random,
        )
    };
    let human = team.humans()[0];
    let Some(team) = records.team_mut(country, number) else { return };
    team.put::<u8>(GOALS_AT[0], goals.0);
    team.put::<u8>(GOALS_AT[1], goals.1);
    if let Some(m) = usize::from(human).checked_sub(1).and_then(|k| records.managers.get_mut(k)) {
        m.set_goal_class(i16::from(goals.1 as i8));
    }
}

/// A player's condition and freshness when a new game loads, in hundredths:
/// a base, a roll of which only the low byte counts, and a shift for some
/// characters. At the easiest difficulty a manager's new squad gets at least
/// 51 to 59.
const CONDITION_BASE: i32 = 3500;
const CONDITION_ROLL: u32 = 1600;
const FRESHNESS_BASE: i32 = 6000;
const FRESHNESS_ROLL: u32 = 2100;
const TRAIT_SHIFT: i32 = 1000;
const EASY_FLOOR: i32 = 5100;
const FULL: i32 = 10_000;
/// Every day without training a player loses half a point of condition and
/// gains freshness, the more the easier the game.
const DAILY_CONDITION_LOSS: i32 = 50;
const RECOVERY: [i32; 5] = [89, 85, 81, 70, 64];
/// Season tickets sell during the preseason, up to half the stadium.
const PRESEASON_DAYS: usize = 42;
const TICKET_SHARE: i64 = 50;
/// Last season's cup winner.
const CUP_WINNER: i64 = 2;

/// The game in progress.
///
/// Clubs are kept in maps ordered by country slot and index, so that a day
/// draws its random numbers in the same order on every run.
#[derive(PartialEq)]
pub struct Season {
    pub year: i32,
    /// Days since the season started.
    pub day: usize,
    pub managers: Vec<Manager>,
    /// The manager whose turn it is.
    pub current: usize,
    /// The country slot the game is played in.
    pub main: usize,
    /// Every club in a league: its squad's rank in the league before a ball
    /// is kicked, and its own goal for the season.
    pub expected: BTreeMap<(usize, usize), (usize, usize)>,
    /// The clubs with a human manager, as the week shows them.
    pub clubs: BTreeMap<(usize, usize), ClubState>,
    /// What the week tells of today's appointment in the planner: the
    /// text of its kind ("Einzelgespräch", "Krankenbesuch") and the last
    /// name of the manager who had it (`IDC_ABLAUF_WOCHE_MELDUNG`).
    pub planner_message: Option<(u16, String)>,
    /// The human managers' talks of the day, by slot (`0x1c5b9e8`).
    pub day_talks: [crate::transfers::DayTalk; 4],
    /// The fee talk a human seller is answering (`0x1c5bf38`), while it
    /// runs.
    pub fee_talk: Option<crate::fee_talk::FeeTalk>,
    /// The loan talk a human bidder takes his turn in (`0x1c5bf58`), while
    /// his dialog is up.
    pub loan_talk: Option<crate::transfers::LoanTalk>,
    /// The purchase talk whose rounds wait on a human frame's turn
    /// (`0x1c5bf38`), while his dialog 319 is up.
    pub purchase_talk: Option<crate::transfers::PurchaseTalk>,
    /// The failed fee talk a human seller makes his terms up for, while
    /// his dialog 4 edits them (`0x1c5bfb2`'s frame at the dialog).
    pub salary_raise: Option<crate::fee_talk::Raise>,
    /// The interview after the match while it runs (`FUN_00660895`), and
    /// the last thirty questions asked in this run of the game, which no
    /// save keeps (`DAT_00b621d8`).
    pub interview: Option<crate::interview::Interview>,
    pub interview_recent: crate::interview::Recent,
    /// The trainer's interview on his club's league match while it
    /// runs (dialog 444, [`crate::sukint`]): the day's settlement
    /// settled his two questions, the dialog asks them.
    pub sukint: Option<crate::sukint::Interview>,
    /// The day's interview fixtures, which wait behind the cup results'
    /// windows: the original flushes its day's displays first
    /// (`FUN_007108d3`'s `FUN_0072f6f3`, whose cup draw window rolls its
    /// order) and only then asks whether an interview is due
    /// (`FUN_00660a72`).
    pub interview_fixtures: Vec<crate::interview::Fixture>,
    /// The last information before the day's human matches while dialog
    /// 96 shows it, a page a match (`CInfoseiteHaupt`'s copy of the list
    /// at `0x1bdd7b8`, `FUN_006fa703`).
    pub prematch: Vec<crate::prematch::Page>,
    /// The day's breaks at half time of the human sides' matches, and the
    /// one dialogs 93 and 499 show (`FUN_0064987a`'s blocks).
    pub halftime: Vec<crate::halftime::Break>,
    pub halftime_at: usize,
    /// The team meeting before a human club's match while dialog 390
    /// holds it (event 0xc5, [`crate::team_meeting`]).
    pub meeting: Option<crate::team_meeting::Meeting>,
    /// The day's human matches while the match screen shows them
    /// (dialog 203, [`crate::live`]), and the minute it stands at.
    pub live: Vec<crate::live::LiveMatch>,
    pub live_minute: i16,
    /// The whole day's row and the tables its sidebar shows.
    pub live_day: crate::live::LiveDay,
    /// Whether the turns are the ones before the clubs' matches, which close
    /// the money's and the club's screens (`FUN_00652a86`).
    pub before_match: bool,
    /// The nation whose coach's week turn runs (`CMyStartDialog::
    /// FUN_00653bab`, event 0xc1): its team stands in [`Season::clubs`]
    /// under [`NATIONAL_SLOT`] while it does.
    pub national_turn: Option<u16>,
    pub random: Random,
    /// The week's donations to other humans' clubs (`CSpenden`, the table
    /// at 0x1bac688, which no save keeps).
    pub donations: Vec<Donation>,
    /// The ticker of jobs come free and lost (`CGefaehrdeteJobs`' list at
    /// `DAT_00a2e55c`, at most fifty entries).
    pub job_notes: Vec<crate::career::JobNote>,
    /// The players' development as dialog 22 shows it, from the last
    /// time they developed (`DAT_008e2cb4`, which no save keeps).
    pub development: crate::development::Report,
    /// The winter break's development waits for its day's morning, the
    /// half week's tick having run at the end of the day before.
    pub winter_due: bool,
    /// The questions the half week's exam drew for the humans
    /// ([`crate::exam`]), waiting for dialog 65, which sits it.
    pub exam: Option<crate::exam::Exam>,
    /// The board election the week's vote at the humans' own club came
    /// out at ([`crate::board_election`]), waiting for dialog 438,
    /// which animates its counts.
    pub ballot: Option<crate::board_election::Poll>,
    /// The loans' ends the options' half week told or asked the humans
    /// ([`crate::deals::decide_options`]), waiting for their dialogs.
    pub loan_ends: Vec<crate::deals::LoanEnd>,
    /// A human club's men the list's closing for loans took off
    /// ([`crate::transfer_week::close_loans`]), waiting for dialog 288.
    pub loans_withdrawn: Vec<crate::transfer_week::LoanWithdrawn>,
    /// The men struck from the transfer list as the day's start copied
    /// them for dialog 321 (`FUN_007cfb84`, read back by `FUN_007cfa73`).
    pub struck: Vec<crate::transfer_week::Struck>,
    /// The staff the week's look found endangered (`FUN_005df411`,
    /// `FUN_005df335`), waiting for dialog 77's post and zeroed behind it
    /// (`FUN_007580f0`).
    pub endangered_jobs: Vec<crate::jobs_at_risk::JobRisk>,
    /// The managers the week's sackings dismissed (`FUN_005df644`,
    /// `FUN_005df566`), waiting for dialog 77's post and zeroed behind it
    /// (`FUN_007580f0`).
    pub dismissed_jobs: Vec<crate::jobs_at_risk::JobRisk>,
    /// The three lists of jobs at risk as dialog 77's post copied them
    /// (`FUN_004aa8df`, event 0xaf).
    pub jobs_report: Option<crate::jobs_at_risk::JobsReport>,
    /// The moved human clubs whose sponsor contract the new season's
    /// clubs' walk dissolved ([`crate::settlement::SponsorEnded`]),
    /// waiting for dialog 21.
    pub sponsor_ends: Vec<crate::settlement::SponsorEnded>,
    /// The player-managers the half week's 0x61 took out of their squads
    /// ([`crate::player_coach::retire`]), waiting for dialog 221.
    pub coach_retired: Vec<usize>,
    /// The humans whose standing the week's judging raised, each told as
    /// event 0x106 ([`crate::judging`]), waiting for dialog 375
    /// ([`crate::skills_raised`]).
    pub skills_raised: Vec<usize>,
    /// Whether the season's statement — dialog 417 as the season end
    /// posts it — has come up in this game.
    pub statement: bool,
    /// Whether the week's end stands held: the original's load (`CDiLoad`,
    /// `DAT_00b5cc04`) holds the market roll and the week-end steps about
    /// it back, and the week's advance sales clear it (`FUN_0064e40f`) —
    /// so the first week end after a load rolls no market.
    pub week_hold: bool,
    /// The friendlies' opponents offered this turn (`CDatenGegnerliste`,
    /// which no save keeps): empty in a fresh program, as after a load.
    pub opponents: crate::friendly::Cache,
    /// The tournaments' screens the day leaves for the human, which the
    /// week shows over itself: the dialog and the tournament.
    pub tournament_screens: Vec<(u16, u32)>,
    /// The halls a human played this session, for their screen.
    pub halls: Vec<crate::hall::Hall>,
    /// The events lately met, twenty at most (`DAT_00a32738`, with
    /// `FUN_005e5e90` asking and `FUN_005e5ee0` adding): a training's
    /// player event is not met twice while it stands here. No save keeps
    /// it, so a load starts it empty.
    pub recent_events: Vec<i32>,
    /// Which humans each human has reported to the association for
    /// doping, by their numbers less one: reporter, then reported
    /// (`DAT_00a2e016`, a row of 0x28 bytes per reporter). No save
    /// keeps it, so a load starts it clear.
    pub reported: [[bool; crate::records::MANAGERS]; crate::records::MANAGERS],
    /// The newspaper's headlines waiting for the next day
    /// (`DAT_01c6ac60`). No save keeps them.
    pub headlines: crate::headlines::Queue,
    /// The item the day's paper went out with, standing for its dialog
    /// until the queue's clear would have followed the close. No save
    /// keeps it.
    pub newspaper: Option<crate::headlines::Item>,
    /// The departures the clubs noted, waiting for their day
    /// (`DAT_00a2ea68`). No save keeps them.
    pub notices: crate::goodbye::Notices,
}

/// A donation to another human's club: by the giving manager, to the club
/// (country and number), the amount. The week's end books it with the
/// club's other income (`FUN_006eeda7`); until then the giver may give no
/// more (`FUN_006eecd7`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Donation {
    pub manager: usize,
    pub club: (u8, i16),
    pub amount: i32,
}

/// What the game follows of a club with a human manager.
#[derive(PartialEq)]
pub struct ClubState {
    /// The squad: the world's for a new game, the save's for a loaded one.
    pub players: Vec<Player>,
    pub lineup: Lineup,
    /// Which of the manager's formations the line-up stands in.
    pub formation: usize,
    pub tickets: i64,
    pub ticket_target: i64,
    /// What the club's training and its manager's time there add to its
    /// cohesion ([`crate::cohesion`]): nothing at the start of a new game.
    pub cohesion_bonus: i32,
    /// Every player's condition, freshness, morale and mood.
    pub fitness: Vec<Fitness>,
    /// Every player's trend and absences, as far as the save tells them.
    pub status: Vec<Status>,
    /// Whether the club has a co-trainer, who can line the team up.
    pub co_trainer: bool,
    /// For a national team, the seasons the game has run (`DAT_00b5cbc8`),
    /// which its cohesion counts; `None` for a club.
    pub national_seasons: Option<i32>,
    /// The line-up's special settings: bit 1 the co-trainer lines the team
    /// up before a match in a system of his choosing, bit 2 in the one it
    /// stands in (the club's extra data +0x2824).
    pub line_up_flags: u16,
    /// Whether the club's league lets three foreigners play at most.
    pub foreigner_rule: bool,
    /// What the team counts for in goal, defence, midfield and attack, as
    /// the save has it; `None` while it is reckoned from the line-up.
    pub strengths: Option<[i32; lineup::PARTS]>,
    /// The week so far: the team's condition and freshness at its start and
    /// after each day.
    pub week: Vec<(i32, i32)>,
    /// Who takes the set pieces and who is captain, in the manager's order
    /// ([`crate::duties`]); none for a club without a human manager.
    pub duties: crate::duties::Lists,
    /// How the team plays, as the tactics screen sets it.
    pub tactics: crate::tactics::Tactics,
    /// Who of the eleven marks whom of the next opponent's, where each
    /// acts, and who goes forward at set pieces (a player's id, 0 none), as
    /// the comparison with the opponent sets them.
    pub marking: crate::marking::Marking,
    pub areas: [crate::marking::Area; FIELD],
    pub set_piece: u16,
    /// The training plan, and the camp and meeting before the next match.
    pub training: crate::training::Training,
    /// Who the detective watches, by id (0 nobody); what the co-trainer
    /// trains when he plans a week.
    pub detective: u16,
    pub co_training: crate::training::CoTraining,
    /// Each player's own training, as the store keeps it (forty entries
    /// for a human club), and the four buttons' states.
    pub individual: Vec<crate::individual::Entry>,
    pub intensity_states: u8,
}

/// How a player is: fit and fresh, in hundredths, and in what spirits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fitness {
    pub condition: i32,
    pub freshness: [i32; 3],
    /// 100 is neither happy nor unhappy (`FULL_MORALE`).
    pub morale: i32,
    /// Around 10 (`NEUTRAL_MOOD`).
    pub mood: i32,
    /// He plays with a knock, at 0.9 of his strength.
    pub knock: bool,
    /// He smokes: his condition counts five less in his form
    /// (`FUN_00457e00`).
    pub smoker: bool,
}

/// The week's end keeps each human club player's form of the day as the
/// form his trend is reckoned against (`FUN_0064e40f`'s `FUN_007863d0`:
/// object +0x0a, R+0x34d), in his record and in the club's state.
pub fn keep_forms(
    records: &mut crate::records::Records,
    clubs: &mut BTreeMap<(usize, usize), ClubState>,
    world: &crate::world::World,
) {
    for (&(slot, index), club) in clubs.iter_mut() {
        let Some(nation) = world.country(slot).map(|c| c.nation) else { continue };
        let squad = records.team(nation, index as u16).map(|t| t.players()).unwrap_or_default();
        for (i, &fitness) in club.fitness.iter().enumerate() {
            let form = crate::lineup::form(fitness);
            if let Some(status) = club.status.get_mut(i) {
                status.last_form = Some(form);
            }
            if let Some(p) = squad.get(i).and_then(|&id| records.player_mut(id)) {
                p.set_last_form(form.clamp(0, i32::from(u8::MAX)) as u8);
            }
        }
    }
}

/// What the line-up's list tells of a player besides his fitness, as the
/// original reckons it from his record (`FUN_00636638`): nothing for a new
/// game.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Status {
    /// The form the list compares today's with, for its trend.
    pub last_form: Option<i32>,
    /// Days of a long absence, and whether its length is not known yet.
    pub long: i32,
    pub long_unknown: bool,
    /// Days the injury still keeps him out.
    pub injured: i32,
    /// Matches suspended in the low six bits; bit 7: how many is not known.
    pub suspended: u8,
    /// Days away from the club, and why, in the low four bits; bit 4 marks
    /// him on the line-up list.
    pub away: i32,
    pub away_kind: u8,
    /// Years his contract still runs.
    pub contract: Option<i32>,
    /// Knocked about ("angeschlagen"), and marked with the dumbbell.
    pub knocked: bool,
    pub dumbbell: bool,
    /// Whether the automatic line-ups always pick him, or never.
    pub always: bool,
    pub never: bool,
    /// League matches this season, and two counts cohesion takes from
    /// them (meaning not traced yet).
    pub matches: u8,
    pub matches_less: [u8; 2],
    /// His caps (L+0x61, the record's +0x266), which a national team's
    /// cohesion counts.
    pub caps: u8,
    /// His id in the save, 0 in a new game; who he understands blindly on
    /// the pitch, and who he does not get on with there, by id.
    pub id: u16,
    /// His nations, 0 none (or not known, in a new game).
    pub nations: [u8; 2],
    pub understands: [u16; 2],
    pub clashes: [u16; 2],
    /// When he came to the club.
    pub joined: Option<NaiveDate>,
    /// He will not be captain; his strength is not known yet (an amateur's);
    /// his doping, as the record keeps it.
    pub no_captain: bool,
    pub strength_unknown: bool,
    pub doping: u8,
    /// His strength is hidden (`FUN_00706acd`): the list does not mark
    /// his contract's end.
    pub strength_hidden: bool,
    /// He may play with an injection despite his injury (`FUN_006ffa39`).
    pub injected: bool,
}

impl ClubState {
    /// A player joins the squad at a place, the club being `key`: those
    /// after it move one place on, in the line-up, the duty lists and the
    /// tactics' picks.
    pub fn insert(&mut self, key: (usize, usize), at: usize, joining: (Player, Fitness, Status)) {
        let shift = |place: &mut usize| {
            if *place >= at {
                *place += 1;
            }
        };
        let lineup = &mut self.lineup;
        lineup.field.iter_mut().chain(lineup.bench.iter_mut()).flatten().for_each(shift);
        self.duties.iter_mut().flatten().for_each(shift);
        for pick in self.tactics.picks.iter_mut().flatten().filter(|p| p.club == key) {
            shift(&mut pick.place);
        }
        let (player, fitness, status) = joining;
        self.players.insert(at, player);
        self.fitness.insert(at, fitness);
        self.status.insert(at, status);
    }

    /// A player leaves the squad at a place, the club being `key`: those
    /// after it move one place back, in the line-up, the duty lists and the
    /// tactics' picks; his own spots fall out of them.
    pub fn leave(&mut self, key: (usize, usize), at: usize) {
        let shift_back = |place: &mut usize| {
            if *place > at {
                *place -= 1;
            }
        };
        let lineup = &mut self.lineup;
        for place in lineup.field.iter_mut().chain(lineup.bench.iter_mut()) {
            match *place {
                Some(p) if p == at => *place = None,
                Some(p) if p > at => *place = Some(p - 1),
                _ => {}
            }
        }
        for list in self.duties.iter_mut() {
            list.retain(|&p| p != at);
            list.iter_mut().for_each(shift_back);
        }
        for slot in self.tactics.picks.iter_mut() {
            let place = slot
                .as_ref()
                .filter(|p| p.club == key)
                .map(|p| p.place.cmp(&at));
            match place {
                Some(std::cmp::Ordering::Equal) => *slot = None,
                Some(std::cmp::Ordering::Greater) => slot.as_mut().unwrap().place -= 1,
                _ => {}
            }
        }
        self.players.remove(at);
        self.fitness.remove(at);
        self.status.remove(at);
    }

    /// A club followed from now on: no season tickets sold yet, the week's
    /// record starting today.
    pub fn new(
        players: Vec<Player>,
        lineup: Lineup,
        fitness: Vec<Fitness>,
        ticket_target: i64,
    ) -> Self {
        let week = vec![team_fitness(&lineup, &fitness)];
        Self {
            players,
            lineup,
            formation: 0,
            tickets: 0,
            ticket_target,
            cohesion_bonus: 0,
            fitness,
            status: Vec::new(),
            co_trainer: false,
            national_seasons: None,
            line_up_flags: 0,
            foreigner_rule: false,
            strengths: None,
            week,
            duties: Default::default(),
            tactics: Default::default(),
            marking: Default::default(),
            areas: Default::default(),
            set_piece: 0,
            training: Default::default(),
            detective: 0,
            co_training: Default::default(),
            individual: vec![Default::default(); crate::individual::ENTRIES],
            intensity_states: 0,
        }
    }
}

impl Fitness {
    /// A player as a new game starts him, with this condition and freshness.
    pub fn new(condition: i32, freshness: i32) -> Self {
        Self {
            condition,
            freshness: [freshness, 0, 0],
            morale: FULL_MORALE,
            mood: NEUTRAL_MOOD,
            knock: false,
            smoker: false,
        }
    }
}

#[derive(PartialEq)]
pub struct Manager {
    pub first_name: String,
    pub last_name: String,
    /// Country slot and club.
    pub club: Option<(usize, usize)>,
    pub national_team: Option<u16>,
    pub level: i32,
    pub difficulty: usize,
    /// The ability the game reads as negotiating skill.
    pub negotiating: i32,
    /// The board's confidence in percent.
    pub confidence: i32,
    /// Job offers on the table, for a manager without a club.
    pub offers: Vec<Offer>,
    /// How the manager gets around between weeks, as the game keeps it:
    /// with the menu bar (0, the default), from the office (1) or a text
    /// menu (2).
    pub menu: u8,
    /// Whether his line-up shows as a list (dialog 429) rather than on the
    /// pitch (147), as he last switched it.
    pub list_view: bool,
    /// The formations he chooses from.
    pub formations: Vec<lineup::Formation>,
    /// His week templates, and what he planned for each week of the
    /// season.
    pub templates: Vec<crate::training::Template>,
    pub weeks: Vec<crate::training::Week>,
    /// How the week's player in individual training is chosen; a camp's
    /// food, going out and control.
    pub individual_rule: u8,
    pub camp_rules: [u8; 3],
    /// Whether his short-term training shows as pictures (dialog 513).
    pub training_pictures: bool,
}

/// A club's next match.
pub struct Match {
    pub day: usize,
    pub matchday: usize,
    /// Country slot and club of both teams, home first.
    pub home: (usize, usize),
    pub away: (usize, usize),
    pub league: String,
}

/// What a new game hands to the calculation, per manager.
pub struct NewManager {
    pub first_name: String,
    pub last_name: String,
    pub club: Option<(usize, usize)>,
    pub national_team: Option<u16>,
    pub level: i32,
    pub difficulty: usize,
    pub negotiating: i32,
}

/// A human manager as he enters the game, without a turn played.
fn new_manager(m: NewManager, confidence: i32, rules: &Rules) -> Manager {
    Manager {
        first_name: m.first_name,
        last_name: m.last_name,
        club: m.club,
        national_team: m.national_team,
        level: m.level,
        difficulty: m.difficulty,
        negotiating: m.negotiating,
        confidence,
        offers: Vec::new(),
        menu: 0,
        list_view: false,
        formations: rules.pitch.new_formations(),
        // The game's own eighteen (`FUN_0074bfa8`).
        templates: rules.training.originals.clone(),
        weeks: vec![Default::default(); crate::records::WEEKS],
        individual_rule: 0,
        camp_rules: if m.club.is_some() { [CAMP_RULE; 3] } else { [0; 3] },
        training_pictures: false,
    }
}

impl Season {
    /// Starts following a human club: its season tickets and its players'
    /// fitness, which the game rolls for every player as it loads a new
    /// game, and which the easiest difficulty raises when a manager takes
    /// the club.
    fn follow(
        &mut self,
        world: &World,
        rules: &Rules,
        manager: usize,
        (slot, index): (usize, usize),
    ) {
        let Some(country) = world.country(slot) else { return };
        let Some(club) = country.clubs.get(index) else { return };
        let easiest = self.managers[manager].difficulty == 0;
        let random = &mut self.random;
        let fitness = club
            .players
            .iter()
            .map(|player| {
                // Only the low byte of the roll counts, with its sign.
                let mut condition =
                    CONDITION_BASE + i32::from(random.below(CONDITION_ROLL) as u8 as i8);
                let mut fresh =
                    FRESHNESS_BASE + i32::from(random.below(FRESHNESS_ROLL) as u8 as i8);
                let [a, b] = player.traits;
                let shift = if a & 8 != 0 || b & 0x40 != 0 {
                    -TRAIT_SHIFT
                } else if a & 4 != 0 || b & 0x202 != 0 {
                    TRAIT_SHIFT
                } else {
                    0
                };
                condition += shift;
                fresh += shift;
                if easiest && condition < EASY_FLOOR {
                    condition = (random.below(9) as i32 + 51) * 100;
                }
                if easiest && fresh < EASY_FLOOR + 100 {
                    fresh = (random.below(9) as i32 + 51) * 100;
                }
                Fitness::new(condition, fresh)
            })
            .collect();
        let league =
            world.leagues_in_play(slot, self.main).iter().position(|l| l.clubs.contains(&index));
        let size =
            league.map_or(18, |l| world.leagues_in_play(slot, self.main)[l].clubs.len()) as i64;
        let rank = self.expected.get(&(slot, index)).map_or(0, |&(rank, _)| rank) as i64;
        let mut target = rules.ticket_base(slot, league.unwrap_or(0)) * (8 - club.fans);
        target = target * (100 + size % 2 - rank) / 100;
        target = match club.last_season & 7 {
            1 => target * 135 / 100,
            6 => target * 120 / 100,
            2 => target * 11 / 10,
            PROMOTED => target * 115 / 100,
            _ => target,
        };
        if club.last_season & 0x40 != 0 {
            target = target * 110 / 100;
        }
        target = target.min(club.capacity * TICKET_SHARE / 100).max(0);
        // A new manager starts with the first formation.
        let lineup = rules.pitch.line_up(&club.players, 0);
        let mut state = ClubState::new(club.players.clone(), lineup, fitness, target);
        // Everyone joined the club the day the game began, as its first
        // calculation records it.
        let joined = Status { joined: Some(calendar::date(self.year, 0)), ..Status::default() };
        state.status = vec![joined; club.players.len()];
        state.duties = duties::choose(&state.players, &state.fitness, &mut state.status);
        self.clubs.insert((slot, index), state);
    }

    /// A day of a game held in records passed for the followed clubs:
    /// each stands as the day left its records ([`crate::load::follow`]),
    /// and the week's record takes the team's condition and freshness.
    /// Nothing is drawn here — the original's day drew all it draws.
    pub fn follow_records(&mut self, records: &crate::records::Records, data: &crate::data::Data) {
        for (&key, state) in &mut self.clubs {
            crate::load::follow(records, data, key, state);
            state.week.push(team_fitness(&state.lineup, &state.fitness));
        }
    }

    /// A day passes for the followed clubs of a new game, which keeps no
    /// records yet: season tickets sell before the league starts, fitness
    /// recovers — there is no training to wear it.
    pub fn pass_day(&mut self) {
        let preseason = self.day < PRESEASON_DAYS;
        let difficulties: BTreeMap<(usize, usize), usize> =
            self.managers.iter().filter_map(|m| Some((m.club?, m.difficulty))).collect();
        for (&(slot, index), state) in &mut self.clubs {
            if preseason && state.tickets < state.ticket_target {
                let sold = (i64::from(self.random.below(5)) + 1) * state.ticket_target / 100;
                state.tickets += sold / 5 * 5;
            }
            let recovery = RECOVERY[difficulties.get(&(slot, index)).copied().unwrap_or(2).min(4)];
            for f in &mut state.fitness {
                f.freshness[1] = f.freshness[2];
                f.freshness[2] = 0;
                f.freshness[0] = (f.freshness[0] + recovery).min(FULL);
                f.condition = (f.condition - DAILY_CONDITION_LOSS).max(0);
            }
            state.week.push(team_fitness(&state.lineup, &state.fitness));
        }
    }

    /// The men a deal took from a followed club leave its state as they
    /// left its records ([`ClubState::leave`]): the original keeps no club
    /// state apart, its club objects load from the records
    /// (`FUN_0063dd1c`). Nothing is drawn.
    pub fn drop_departed(&mut self, records: &crate::records::Records, data: &crate::data::Data) {
        for (&key, state) in &mut self.clubs {
            let team = data
                .world
                .country(key.0)
                .zip(u16::try_from(key.1).ok())
                .and_then(|(country, number)| records.team(country.nation, number));
            let Some(squad) = team.map(|t| t.players()) else { continue };
            while let Some(at) = state.status.iter().position(|s| s.id != 0 && !squad.contains(&s.id)) {
                state.leave(key, at);
            }
        }
    }

    /// A new week starts the panels' records afresh.
    pub fn start_week(&mut self) {
        for state in self.clubs.values_mut() {
            state.week = vec![team_fitness(&state.lineup, &state.fitness)];
        }
    }

    /// A new week of the season begins (`FUN_0074e870`): for each manager
    /// with a club the past week keeps what it had, and the club's plan
    /// starts from the week's template, or empty.
    pub fn begin_week(&mut self) {
        let week = self.day / crate::training::DAYS;
        for manager in &mut self.managers {
            let Some(club) = manager.club.and_then(|key| self.clubs.get_mut(&key)) else {
                continue;
            };
            if let Some(past) = week.checked_sub(1).and_then(|w| manager.weeks.get_mut(w))
                && !past.done
            {
                past.done = true;
                let template = usize::try_from(past.template - 1).ok();
                if let Some(t) = template.and_then(|t| manager.templates.get(t)) {
                    past.template_name.clone_from(&t.name);
                }
                let player = club.status.iter().position(|s| s.id == past.player && s.id != 0);
                if let Some(p) = player.and_then(|p| club.players.get(p)) {
                    past.player_name = match p.first_name.chars().next() {
                        Some(initial) => format!("{}, {initial}.", p.last_name),
                        None => p.last_name.clone(),
                    };
                }
            }
            let Some(entry) = manager.weeks.get_mut(week) else { continue };
            let template = usize::try_from(entry.template - 1).ok();
            let sessions = template.and_then(|t| manager.templates.get(t)).map(|t| t.week);
            club.training.start_week(sessions.as_ref());
            entry.condition = lineup::average(club, lineup::condition) as u8;
            entry.freshness = lineup::average(club, lineup::freshness) as u8;
        }
    }

    /// A manager takes over a club.
    pub fn take_club(
        &mut self,
        world: &World,
        rules: &Rules,
        manager: usize,
        club: (usize, usize),
    ) {
        let level = self.managers[manager].level;
        let confidence = taking_confidence(world, club, level, &mut self.random);
        let m = &mut self.managers[manager];
        m.club = Some(club);
        m.confidence = season_start_confidence(world, club, confidence);
        m.offers.clear();
        m.camp_rules = [CAMP_RULE; 3];
        self.follow(world, rules, manager, club);
    }

    /// The manager takes the club as a game held in records does: the
    /// taking drew in the records ([`crate::accept::take`]) and the club is
    /// followed as they hold it, so nothing is drawn here.
    pub fn take_held_club(&mut self, manager: usize, club: (usize, usize), confidence: i32) {
        let m = &mut self.managers[manager];
        m.club = Some(club);
        m.confidence = confidence;
        m.offers.clear();
        m.camp_rules = [CAMP_RULE; 3];
    }

    /// A human joining the running game (`FUN_006c5005`) stands at `at`
    /// among the managers, without a club; the managers behind him move
    /// down, the current one with them.
    pub fn newcomer(&mut self, rules: &Rules, at: usize, m: NewManager) {
        let at = at.min(self.managers.len());
        self.managers.insert(at, new_manager(m, 0, rules));
        if self.current >= at && self.managers.len() > 1 {
            self.current += 1;
        }
    }

    pub fn date(&self) -> NaiveDate {
        calendar::date(self.year, self.day)
    }

    pub fn manager(&self) -> Option<&Manager> {
        self.managers.get(self.current)
    }

    /// The team the turn's line-up works on: the national team (the
    /// hub's club 200) through its coach's week turn, else his club.
    pub fn lined_up(&self) -> Option<(usize, usize)> {
        match self.national_turn {
            Some(nation) => Some((NATIONAL_SLOT, usize::from(nation))),
            None => self.manager()?.club,
        }
    }

    /// A club's next league match from today on.
    pub fn next_match(
        &self,
        world: &World,
        calendar: &Calendar,
        club: (usize, usize),
    ) -> Option<Match> {
        self.next_match_from(world, calendar, club, self.day)
    }

    /// A club's next league match from a day of the season on.
    pub fn next_match_from(
        &self,
        world: &World,
        calendar: &Calendar,
        (slot, club): (usize, usize),
        from: usize,
    ) -> Option<Match> {
        let country = world.country(slot)?;
        let leagues = world.leagues_in_play(slot, self.main);
        let (index, league, position) = leagues.iter().enumerate().find_map(|(i, league)| {
            Some((i, league, league.clubs.iter().position(|&c| c == club)?))
        })?;
        let row = calendar.row(country.nation, index)?;
        let mut day = from;
        loop {
            let (found, matchday) = calendar.next_matchday(row, day)?;
            let pairings = league.fixtures.get(matchday - 1);
            if let Some(&(home, away)) = pairings
                .and_then(|p| p.iter().find(|&&(home, away)| home == position || away == position))
            {
                return Some(Match {
                    day: found,
                    matchday,
                    home: (slot, league.clubs[home]),
                    away: (slot, league.clubs[away]),
                    league: league.name.clone(),
                });
            }
            day = found + 1;
        }
    }
}

/// The board's confidence in a manager who takes over a club: 65 to 68 %,
/// plus half the level and three times what the club's file says of its
/// board, up to 100 %.
fn taking_confidence(
    world: &World,
    (slot, club): (usize, usize),
    level: i32,
    random: &mut Random,
) -> i32 {
    let board = world.country(slot).and_then(|c| c.clubs.get(club)).map_or(0, |c| c.board as i32);
    let taken = CONFIDENCE_BASE
        + random.below(CONFIDENCE_LUCK) as i32
        + level / 2
        + CONFIDENCE_PER_BOARD * board;
    taken.clamp(CONFIDENCE_BASE, CONFIDENCE_MAX)
}

/// At the start of a season the board warms up, and counts the time the
/// manager has been at the club — a year, the way the game reckons it for
/// someone new — and a cup win the season before.
fn season_start_confidence(world: &World, (slot, club): (usize, usize), confidence: i32) -> i32 {
    let warmed = match SEASON_WARM_UP.iter().find(|&&(below, _)| confidence < below) {
        Some(&(_, warm_up)) => (confidence + warm_up).min(CONFIDENCE_MAX),
        None => confidence,
    };
    let cup_winner = world
        .country(slot)
        .and_then(|c| c.clubs.get(club))
        .is_some_and(|c| c.last_season & 7 == CUP_WINNER);
    let tenure = if cup_winner { 3 } else { 1 };
    (warmed + tenure).min(CONFIDENCE_MAX)
}

/// The team's condition and freshness as the week panel shows them: the
/// average over the line-up and the bench, plus one, up to 100.
fn team_fitness(lineup: &Lineup, fitness: &[Fitness]) -> (i32, i32) {
    let squad: Vec<usize> = lineup.squad().collect();
    if squad.is_empty() {
        return (50, 50);
    }
    let (mut condition, mut freshness) = (0, 0);
    for &i in &squad {
        let f = lineup::fitness_of(fitness, i);
        condition += f.condition / 100;
        freshness += (f.freshness.iter().sum::<i32>()).clamp(0, FULL) / 100;
    }
    let n = squad.len() as i32;
    ((condition / n + 1).min(100), (freshness / n + 1).min(100))
}

#[cfg(test)]
mod form_tests {
    /// From the original's SeasonEnd364 every played club's verdict on its
    /// season comes out as NewSeason000 has it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_seasons_verdicts_come_out_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let load = |name: &str| crate::records::Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut b, n) = (load("SeasonEnd364.an3"), load("NewSeason000.an3"));
        let data = crate::data::Data::load(&dir).unwrap();
        close_goals(&mut b, &data.rules);
        let (mut clubs, mut moved) = (0, 0);
        for country in crate::opponent::played_nations(&n) {
            for t in 0..n.countries.team_count(usize::from(country)).max(0) as u16 {
                let (x, y) = (b.team(country, t).unwrap(), n.team(country, t).unwrap());
                assert_eq!(x.get::<i8>(0x137), y.get::<i8>(0x137), "{country}/{t}");
                clubs += 1;
                moved += i32::from(y.get::<i8>(0x137) != 0);
            }
        }
        assert!(clubs > 200 && moved > 100, "{moved} of {clubs}");
    }

    /// On the original's NewSeason000, by its own squad ranks, every played
    /// club's expected goal comes out as the original's, and the goal the
    /// board asks is that one or one step harder.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_boards_season_goals_come_out_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let n = crate::records::Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mut b = crate::records::Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        open_goals(&mut b, &data.rules, &mut Random::new(7));
        let mut clubs = 0;
        for country in crate::opponent::played_nations(&n) {
            for t in 0..n.countries.team_count(usize::from(country)).max(0) as u16 {
                let (x, y) = (b.team(country, t).unwrap(), n.team(country, t).unwrap());
                assert_eq!(x.get::<u8>(0x135), y.get::<u8>(0x135), "{country}/{t}");
                let expected = x.get::<u8>(0x135);
                let harder = if x.level() >= 10 { expected } else {
                    let top = x.level() == 0;
                    let h = data.rules.harder.get(usize::from(expected)).map_or(0, |&h| h as i8);
                    let v = if h > 11 { 11 } else { data.rules.offer_goals[usize::from(!top)][h.max(0) as usize] as u8 };
                    if x.linked()[0] >= 0 && v == 2 { 4 } else { v }
                };
                assert!(y.get::<u8>(0x136) == expected || y.get::<u8>(0x136) == harder, "{country}/{t}: {} of {expected} {harder}", y.get::<u8>(0x136));
                clubs += 1;
            }
        }
        assert!(clubs > 200);
    }

    use super::*;

    /// The week's end over the original's save A: every player of the
    /// human club keeps the form of the day, the record's and the club
    /// state's trend form alike, as the line-up shows it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_week_keeps_the_forms_for_the_trend() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = crate::records::Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let slot = (0..crate::world::SLOTS).find(|&s| data.world.country(s).is_some_and(|c| c.nation == 14)).unwrap();
        let key = (slot, 84);
        let mut clubs = BTreeMap::new();
        clubs.insert(key, crate::load::club(&records, &data, key).unwrap());
        let squad = records.team(14, 84).unwrap().players();
        let changed = squad.iter().enumerate().any(|(i, &id)| {
            i32::from(records.player(id).unwrap().last_form()) != crate::lineup::form(clubs[&key].fitness[i])
        });
        assert!(changed, "the save's trend forms are a week old");
        keep_forms(&mut records, &mut clubs, &data.world);
        for (i, &id) in squad.iter().enumerate() {
            let form = crate::lineup::form(clubs[&key].fitness[i]);
            assert_eq!(i32::from(records.player(id).unwrap().last_form()), form, "player {id}");
            assert_eq!(clubs[&key].status[i].last_form, Some(form));
        }
    }

    /// A day of the kept saves' worlds: the round takes fifty of every
    /// human player's condition in the records and the date steps. Each
    /// club the season follows then stands as a load of the day reads it
    /// — fitness, the injuries a day shorter, the season tickets — and
    /// following it draws nothing, where the replica's own day drew for
    /// the tickets.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_loaded_games_clubs_follow_the_days_records() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let (mut healing, mut followed) = (0, 0);
        for name in ["A", "A2", "Probe1", "S2", "S2c", "S2late", "S2late3"] {
            let path = keeps.join(format!("{name}.an3"));
            let mut records = crate::records::Records::from_save(Save::read(&path).unwrap()).unwrap();
            let mut season = crate::load::season(&records, &data, Random::from_state(12345, 67890));
            followed += season.clubs.len();
            season.start_week();
            let before: BTreeMap<(usize, usize), Vec<(i32, i32)>> = season
                .clubs
                .iter()
                .map(|(&key, club)| (key, club.fitness.iter().zip(&club.status).map(|(f, s)| (f.condition, s.injured)).collect()))
                .collect();
            let mut dice = Random::from_state(1, 2);
            let weekday = i32::from(records.globals.day()) % 7;
            crate::world_day::day(&mut records, weekday, &data.rules.discipline.mood, &mut dice);
            let held = season.random.clone();
            season.follow_records(&records, &data);
            assert!(season.random == held, "{name}: following the records draws nothing");
            for (&key, club) in &season.clubs {
                let read = crate::load::club(&records, &data, key).unwrap();
                assert_eq!(club.fitness, read.fitness, "{name}");
                assert_eq!(club.status, read.status, "{name}");
                assert_eq!(club.tickets, read.tickets, "{name}");
                for (&(condition, injured), (f, s)) in before[&key].iter().zip(club.fitness.iter().zip(&club.status)) {
                    assert_eq!(f.condition, (condition - 50).max(0), "{name}: player {}", s.id);
                    assert_eq!(s.injured, (injured - 1).max(0), "{name}: player {}", s.id);
                    healing += usize::from(injured > 0);
                }
                assert_eq!(club.week.len(), 2);
                assert_eq!(club.week[1], team_fitness(&club.lineup, &club.fitness));
            }
        }
        assert!(followed >= 3 && healing > 0, "{followed} clubs followed, {healing} injured");
    }

    /// A day's news frees tomorrow's units in the club's records
    /// (`FUN_0074d5a6`); the followed club takes its plan from there, so
    /// the next day's training finds them free, and the week's start
    /// writes the club's plan back.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_followed_clubs_training_plan_is_the_one_its_records_hold() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept").join("A.an3");
        let data = crate::data::Data::load(&dir).unwrap();
        let mut records = crate::records::Records::from_save(Save::read(&path).unwrap()).unwrap();
        let mut season = crate::load::season(&records, &data, Random::from_state(12345, 67890));
        let human = |records: &crate::records::Records, (slot, index): (usize, usize)| {
            let nation = data.world.country(slot)?.nation;
            usize::from(records.team(nation, u16::try_from(index).ok()?)?.human()).checked_sub(1)
        };
        let key = *season.clubs.keys().find(|&&key| human(&records, key).is_some()).expect("a human club");
        let h = human(&records, key).unwrap();
        let mut plan = records.extras[h].plan();
        plan[4 * crate::training::SESSIONS..5 * crate::training::SESSIONS].fill(crate::training::FREE);
        plan[0] = 16;
        records.extras[h].set_plan(plan);
        season.follow_records(&records, &data);
        assert_eq!(season.clubs[&key].training.plan(), plan);
        season.clubs.get_mut(&key).unwrap().training.set_unit(4, 0, 6);
        crate::load::store_plan(&mut records, &data, key, &season.clubs[&key]);
        assert_eq!(records.extras[h].plan()[4 * crate::training::SESSIONS], 6);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// Four managers as a new game writes them into its records, three of
    /// them taking a club; the seed runs the records' reading and the
    /// clubs' follow.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_same_seed_gives_the_same_week() {
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let world = &data.world;
        let germany = world.country(0).unwrap();
        let club = |name: &str| germany.clubs.iter().position(|c| c.name == name).map(|c| (0, c));
        let trainer = |name: &str| crate::newgame::Trainer {
            first_name: name.into(),
            last_name: "Test".into(),
            ..crate::newgame::Trainer::default()
        };
        // Several followed clubs, so that the order they are passed in counts.
        let week = |seed| {
            let mut records = crate::records::Records::blank();
            let mut random = Random::new(seed);
            for name in ["A", "B", "C", "D"] {
                crate::land_managers::create(&mut records, &data.rules, &trainer(name), &mut random)
                    .unwrap();
            }
            let mut season = crate::load::season(&records, &data, random);
            season.managers.iter_mut().zip([0, 2, 4, 1]).for_each(|(m, d)| m.difficulty = d);
            for (m, name) in (0..3).zip(["FC Bayern München", "SpVgg Unterhaching", "Hamburger SV"]) {
                season.take_club(world, &data.rules, m, club(name).unwrap());
            }
            assert_eq!(season.clubs.len(), 3);
            season.start_week();
            for _ in 0..7 {
                season.pass_day();
                season.day += 1;
            }
            season
        };
        assert!(week(7) == week(7), "two weeks from the same seed differ");
        assert!(week(7) != week(8), "two weeks from different seeds are the same");
    }
}
