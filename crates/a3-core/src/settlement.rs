//! The season's settlement (`FUN_00621909`): at the season's end, before
//! the yearly statement, the human managers first get what their season's
//! place and gates owe them (`FUN_0062292a`), then every club of the
//! countries played closes its books (`FUN_00621998`, `FUN_006219d2`). The
//! season's achievements pay the team bonuses, the main sponsor's extras
//! and, where a human manages the club, his own premium for a title or a
//! promotion (`FUN_006228c0`); the season's result is taxed and, for a
//! club gone public, a fifth of what is left goes out as dividends; the
//! result joins the last seasons' and the cash.
//!
//! The cup's rounds pay from here too: every tie's winner gets
//! [`cup_premium`] where the round is played (`FUN_006cebcd`, and for the
//! final `FUN_006cec7f`); the board's swing the original raises beside
//! it (`FUN_006cdb29`) is [`crate::standing::board`]'s.
//!
//! Each human club also keeps its season in the archive: the balance row,
//! the transfer net and the sponsor's money of the season that just closed
//! go into its manager's Extra block behind the past seasons
//! ([`archive`] — `FUN_00633539`, `FUN_006337b9` and `FUN_00633a30`), as
//! does the past season of gates and sales the development pages draw
//! behind their curves (`FUN_0063410d`), where the Saisonbilanzen and the
//! stadium pages read them out again.
//!
//! Left out here, all of it for the humans or outside the club's books: the
//! fans' mood after a title (`FUN_007144e4`), what the
//! sponsors weigh for a human club (`FUN_006d5a85`), the manager's score,
//! and the
//! dividends paid into the managers' own shares (`FUN_00406fea`). The
//! season's bookings stay until the new season clears them
//! ([`clear_bookings`] — `FUN_0042b2fc` per club of the countries
//! played, `FUN_00672839` in each), which the replica's new season calls
//! along with the counters and the leagues ([`open_season`]); what the
//! original sets back up beside the clearing — the ticket target
//! (`FUN_0067324c`), the class template's rows and the sponsor, TV and
//! national-team money — it has not built.
//!
//! Checked against the original's last day before its season end and its
//! first day after: with the season's end before it as the cycle runs it —
//! the flags ([`crate::promotion::flag`]), the retirements, the agreed
//! transfers ([`crate::deals`]) and the free agents
//! ([`crate::free_agents`], the youths leaving the youth among them) — and
//! the generator started from the state the last day keeps, all 212 clubs
//! settle to the euro: the chain draws what the original's does, draw for
//! draw (19,537 of them against the oracle's trace from its season end's
//! first draw to its settlement), so the risers, the development and the
//! free agents' clubs come out the same. The save's state stands at the
//! season end's start: a game loaded from it plays the day's matches and
//! club walks first (33,210 draws), which the session that kept it had
//! behind it, so the oracle's own turn from that save parts in 31 clubs —
//! from its dump at the season end's start (day 368) the chain meets its
//! new season on all 212 as well.

use chrono::{Datelike, NaiveDate};

use crate::finances::{CLUB_TO_TEAM, booked_result, result, transfer_net};
use crate::league::{self, LeagueTables};
use crate::mood::MoodTables;
use crate::random::Random;
use crate::records::{Globals, Manager, Records, SeasonBalance, SeasonHistory, Team};

/// The tax rate in percent (`DAT_00b5dfa9`); the money events move it by
/// two at a time, within eight of its base (`DAT_00b5dfaa`).
const TAX_RATE: usize = 0xb5dfa9;
/// The season's achievements in the team record (`f_110`): bit 1 the
/// title, 4 promotion, 8 relegation, 0x10 a European place
/// (`FUN_0069a161`, `FUN_0069a1e1`, `FUN_0069a221`, `FUN_0069a0e1`).
const ACHIEVEMENTS: usize = 0x110;
const TITLE: u16 = 0x1;
const PROMOTED: u16 = 0x4;
const RELEGATED: u16 = 0x8;
const EUROPE: u16 = 0x10;
/// A public company's flag in the team record (`f_924` bit 1,
/// `FUN_0069d71d`).
const PUBLIC: usize = 0x924;
/// The club's flags copied from the team's +0x874 (`f_0fd`): with bit 8
/// the main sponsor pays no extras.
const SPONSOR_FLAGS: usize = 0x874;
const NO_EXTRAS: u8 = 0x8;
/// The club's fields (club object offsets, the team's sit
/// [`CLUB_TO_TEAM`] further on): its cash, the prize money, the team
/// bonuses paid, the main sponsor's money and the tax, the dividends paid
/// and the shares sold.
const CASH: usize = 0x210;
const PRIZE_MONEY: usize = 0x248;
const BONUSES_PAID: usize = 0x288;
const SPONSOR_MONEY: usize = 0x2f4;
/// The sponsor's money stands in three fields: what it pays weekly, what
/// the contracts' extras add, and what the season's events left; the
/// archive's row of the season keeps all three summed
/// ([`archive`], `FUN_00633a30`).
const SPONSOR_EXTRA: usize = 0x2f8;
const SPONSOR_EVENTS: usize = 0x2fc;
const TAX: usize = 0x310;
const DIVIDENDS: usize = 0x2d4;
const SHARES_SOLD: usize = 0x2d0;
/// The season's bookings in the club's fields that the new season's
/// start clears: the two blocks of season fields, the eight dwords
/// behind them and the ticket sales plan — five rows of two bytes at
/// each of four places (`FUN_00672839`); the cash at +0x210 between the
/// blocks keeps what the season made.
const BOOKED_BLOCKS: [usize; 2] = [0x120, 0x228];
const BOOKED_LEN: usize = 0xf0;
const CLEARED_DWORDS: usize = 0x470;
const PLAN_ROWS: [usize; 4] = [0x49c, 0x4a6, 0x4b0, 0x4ba];
/// Beside them it puts +0x498 to nought, +0x492 to fifty, and +0x9ec —
/// which the team record holds at +0x374 — to nought.
const CLEARED_498: usize = 0x498;
const FIFTY_AT: usize = 0x492;
const TEAM_9EC: usize = 0x374;
/// The attendance plan the new season stands up again: the season's home
/// games, kept at the team record's +0x92e for `FUN_0069e34e` to read
/// back as the divisor of the expected crowd (`FUN_00621143`); the
/// money trouble's cap — its byte of thousands at +0x851, its flag bit
/// at +0x379 — and the plan itself at the club's +0x120 (`FUN_0042b589`).
const DIVISOR_AT: usize = 0x92e;
const NO_GATES_PLAN: i32 = 5000;
const CAP_AT: usize = 0x851;
const CAP_FLAG: usize = 0x379;
const CAPPED: u8 = 4;
/// The main sponsor: whether there is one, the percent its money shrinks
/// by on relegation, its extras for a title or a promotion and for a
/// European place.
const SPONSOR: usize = 0x509;
const RELEGATION_CUT: usize = 0x50a;
const TITLE_EXTRA: usize = 0x514;
const EUROPE_EXTRA: usize = 0x518;
/// The main sponsor's attendance contract: the average home gate it asks
/// the season to reach, and the bonus it pays into its money once the
/// club's own gates do (`FUN_0062292a`, dialog 246).
const ATTENDANCE: usize = 0x52c;
const ATTENDANCE_BONUS: usize = 0x528;
/// The main sponsor's cup extras, both into its money: for every round the
/// club reaches, and for the final won (`FUN_006cebcd`, `FUN_006cec7f`).
const CUP_ROUND_EXTRA: usize = 0x520;
const CUP_FINAL_EXTRA: usize = 0x51c;
/// Its extra for a European cup won (`FUN_00422728`).
const EUROPE_TITLE_EXTRA: usize = 0x524;
/// The team bonuses' mode (0 paid, 1 halved, others none; `FUN_0062266a`)
/// and the bonuses each player gets for the title, a European place, the
/// promotion and the last one, paid unless the club goes down.
const BONUS_MODE: usize = 0x5b8;
const TITLE_BONUS: usize = 0x5c8;
const EUROPE_BONUS: usize = 0x5cc;
const PROMOTED_BONUS: usize = 0x5d0;
const LAST_BONUS: usize = 0x5d4;
/// The prize money by place the English first division pays
/// (`FUN_0062286e`, `DAT_00a3b314`, `DAT_00a3b37c`): the club's country
/// number and class as the club object holds them.
const ENGLAND: usize = 16;
const PRIZE_CLASS: u8 = 1;
const PRIZE_BASE: u32 = 2_000_000;
const PRIZE_STEP: u32 = 100_000;
/// The last three seasons' results, newest first (club +0xe10, kept at
/// the team's +0x908).
const PAST_RESULTS: [usize; 3] = [0x908, 0x910, 0x918];
/// The most a dividend comes to.
const MOST_DIVIDEND: i64 = 2_000_000_000;
/// What the archive's row keeps the result within: the original writes the
/// row's four bytes from what overflows 0x77359401 up to two thousand
/// million and what lies below its negative back to minus two thousand
/// million (`FUN_006219d2` before `FUN_00633539`).
const MOST_RESULT: i64 = 2_000_000_000;

fn club<T: crate::records::Field>(team: &Team, at: usize) -> T {
    team.get(at + CLUB_TO_TEAM)
}

fn put<T: crate::records::Field>(team: &mut Team, at: usize, value: T) {
    team.put(at + CLUB_TO_TEAM, value);
}

fn add(team: &mut Team, at: usize, v: i32) {
    let old = club::<i32>(team, at);
    put(team, at, old.wrapping_add(v));
}

/// Settles the season of every club of the countries played: the main
/// one first, then the others in their order. Before the books close, the
/// humans in their slots get what their club's place and gates owe them.
pub fn settle_season(records: &mut Records, tables: &LeagueTables) {
    let rate = records.globals.get::<u8>(TAX_RATE);
    let globals = &records.globals;
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let countries: Vec<i16> =
        std::iter::once(globals.main_country()).chain(globals.more_countries()[..more].iter().copied()).collect();
    let humans = usize::from(records.globals.humans());
    for n in 0..humans {
        let Some(manager) = records.human_slot(n) else { continue };
        let (country, number) = (records.managers[manager].country(), records.managers[manager].team());
        if country == 0 {
            continue;
        }
        let Some(i) = records.team_index(country, number) else { continue };
        let class = league::class(records, tables, &records.teams[i]);
        let size = league::teams(records, records.teams[i].country(), records.teams[i].level());
        let played = usize::from(records.teams[i].home_games()).min(records.teams[i].gates().len());
        let gates: i32 = records.teams[i].gates()[..played].iter().sum();
        let (manager, team) = (&mut records.managers[manager], &mut records.teams[i]);
        reach_the_goal(manager, team, class);
        attendance_bonus(team, gates, size);
    }
    for country in countries {
        let Ok(country) = usize::try_from(country) else { continue };
        let first = usize::try_from(records.countries.first_team(country)).unwrap_or(0);
        let count = usize::try_from(records.countries.team_count(country)).unwrap_or(0);
        for i in first..first.saturating_add(count).min(records.teams.len()) {
            let manager = manager_of(records, i).map(|m| &mut records.managers[m]);
            settle(&mut records.teams[i], manager, country, rate);
            archive(records, i);
        }
    }
}

/// The human manager of the club at `i`, the one the club names in its
/// [second human byte](Team::humans) — none for a club the game runs.
fn manager_of(records: &Records, i: usize) -> Option<usize> {
    let team = &records.teams[i];
    if team.humans()[1] == 0 {
        return None;
    }
    let (country, number) = (u16::from(team.country()), u16::from(team.number()));
    records.managers.iter().position(|m| m.country() == country && m.team() == number)
}

/// What reaching the class he set pays the manager (`FUN_0062292a`): his
/// premium joins his own money and the club's bonuses, but only once the
/// place reaches the class his goal asks for.
fn reach_the_goal(manager: &mut Manager, team: &mut Team, class: i32) {
    if i32::from(manager.goal_class()) <= class {
        let v = manager.goal_premium();
        manager.set_cash(manager.cash().wrapping_add(v));
        add(team, BONUSES_PAID, v);
    }
}

/// The bonus the main sponsor's attendance contract pays (`FUN_0062292a`,
/// `FUN_006210c4`): what the season's home games brought in, counted as an
/// average over the league's other teams, has to reach what the contract
/// asks for.
fn attendance_bonus(team: &mut Team, gates: i32, size: i32) {
    // A league of none asks 100000; of one the original divides by nought.
    let limit = if size < 2 { 100_000 } else { gates / (size - 1) };
    let extras = club::<u8>(team, SPONSOR) != 0 && team.get::<u8>(SPONSOR_FLAGS) & NO_EXTRAS == 0;
    if extras && club::<i32>(team, ATTENDANCE) <= limit {
        add(team, SPONSOR_MONEY, club::<i32>(team, ATTENDANCE_BONUS));
    }
}

/// What one cup round leaves with the club that came through it
/// (`FUN_006cebcd`, which the winner of every tie gets): the contract's
/// premium for the trainer's cup rounds joins the manager's own money and
/// the bonuses the club has paid, guarded by the club's first human byte,
/// its trainer — the original hands it to that man, and where a human runs
/// the club he is the club's manager anyway. The main sponsor pays its
/// extra for a round reached into its money. The final won brings the
/// sponsor's second extra and the premium for a title (`FUN_006cec7f`
/// with `FUN_006228c0`, the same pay a league title brings).
fn cup_round(team: &mut Team, mut manager: Option<&mut Manager>, won_the_final: bool) {
    if team.humans()[0] != 0
        && let Some(manager) = manager.as_deref_mut()
    {
        let v = manager.cup_premium();
        manager.set_cash(manager.cash().wrapping_add(v));
        add(team, BONUSES_PAID, v);
    }
    let extras = club::<u8>(team, SPONSOR) != 0 && team.get::<u8>(SPONSOR_FLAGS) & NO_EXTRAS == 0;
    if extras {
        add(team, SPONSOR_MONEY, club::<i32>(team, CUP_ROUND_EXTRA));
        if won_the_final {
            add(team, SPONSOR_MONEY, club::<i32>(team, CUP_FINAL_EXTRA));
        }
    }
    if won_the_final {
        pay_premium(team, manager.as_deref_mut());
    }
}

/// The same, looked up by club: nothing for a club the game runs and no
/// cup of its own. An amateur club past its country's teams (England's
/// lower clubs in its cup, [`crate::amateur_club`]) keeps no team: the
/// original pays the blank club object the cache fills for it
/// (`FUN_0063d949`), with no human and no sponsor, so the round leaves it
/// nothing; its number must not point past into the next country's team.
pub fn cup_premium(records: &mut Records, country: u16, number: u16, won_the_final: bool) {
    if crate::amateur_club::view_at(records, country, number).is_some() {
        if let Some(team) = records.team_mut(country, number) {
            cup_round(team, None, won_the_final);
        }
        return;
    }
    let Some(i) = records.team_index(country, number) else {
        return;
    };
    let manager = manager_of(records, i).map(|m| &mut records.managers[m]);
    cup_round(&mut records.teams[i], manager, won_the_final);
}

/// A European cup won (`FUN_00422728`): the main sponsor pays its extra
/// for it (+0x524) into its money unless it pays no extras, and the human
/// running the club takes his premium for a title (`FUN_006228c0`).
pub fn europe_title(records: &mut Records, country: u16, number: u16) {
    let Some(i) = records.team_index(country, number).filter(|&i| i < records.teams.len()) else {
        return;
    };
    let manager = manager_of(records, i).map(|m| &mut records.managers[m]);
    let team = &mut records.teams[i];
    if club::<u8>(team, SPONSOR) != 0 && team.get::<u8>(SPONSOR_FLAGS) & NO_EXTRAS == 0 {
        add(team, SPONSOR_MONEY, club::<i32>(team, EUROPE_TITLE_EXTRA));
    }
    pay_premium(team, manager);
}

/// A title with no sponsor's extra (the European supercup's,
/// `FUN_0042190a`): only the human running the club takes his premium
/// (`FUN_006228c0`).
pub fn title_premium(records: &mut Records, country: u16, number: u16) {
    let Some(i) = records.team_index(country, number).filter(|&i| i < records.teams.len()) else {
        return;
    };
    let manager = manager_of(records, i).map(|m| &mut records.managers[m]);
    pay_premium(&mut records.teams[i], manager);
}

/// What a title or a promotion pays the human running the club, on top of
/// what his players get (`FUN_006228c0`): his premium joins his own money
/// and the bonuses the club has paid. The club's second human byte names
/// him, which is why the caller hands him over only for a human club.
fn pay_premium(team: &mut Team, manager: Option<&mut Manager>) {
    let Some(manager) = manager else { return };
    let v = manager.title_premium();
    manager.set_cash(manager.cash().wrapping_add(v));
    add(team, BONUSES_PAID, v);
}

/// What the season's end keeps of a human club's season in its manager's
/// archive: the season's balance row, the transfers' net and the sponsor's
/// money of the season that just closed (`FUN_00633539`, `FUN_006337b9`
/// and `FUN_00633a30`, the three at the tail of the club's settlement),
/// and the past season the development pages draw, which the original
/// appends in the same breath as it clears the club's gates and sales
/// (`FUN_0063410d` in `FUN_0071d0a4`). The row's place keeps no star: the
/// interim gap's bit, the club object's +0x100 bit 0x80, has no home in
/// the save.
fn archive(records: &mut Records, i: usize) {
    let team = &records.teams[i];
    if team.humans() == [0, 0] {
        return;
    }
    let slot = usize::from(team.human());
    if slot == 0 || slot > 4 {
        return;
    }
    let (year, win) = (records.globals.start_year() as i16, records.win_points(team.country()));
    let row = balance_row(team, i16::from(records.globals.main_country()), year, win);
    let (net, sponsor) = (
        transfer_net(team),
        club::<i32>(team, SPONSOR_MONEY)
            .wrapping_add(club::<i32>(team, SPONSOR_EXTRA))
            .wrapping_add(club::<i32>(team, SPONSOR_EVENTS)),
    );
    let Some(extra) = records.extras.get_mut(slot - 1) else { return };
    extra.add_balance(row);
    extra.add_transfer(year, net);
    extra.add_sponsor(year, sponsor);
    extra.add_history(history_row(team));
}

/// The row the season's end hands the development pages to keep
/// (`FUN_0063410d` called from `FUN_0071d0a4`): the gates of the home
/// games played, the pair the club carries at +0x120 and +0x124 — what it
/// plans its spectators at and the season tickets' target — and the
/// league's level, no class above the second.
fn history_row(team: &Team) -> SeasonHistory {
    let played = usize::from(team.home_games()).min(team.gates().len());
    SeasonHistory {
        gates: team.gates()[..played].iter().sum(),
        planned: team.planned(),
        tickets: team.ticket_target(),
        level: team.level().min(2),
    }
}

/// The row the archive keeps of the season just settled (`FUN_00633539`):
/// the year the season started, the league's class — the Saisonbilanzen
/// page reads it out of the club's own class, and only the main country's
/// leagues have classes (`FUN_006755b8`) —, the place in the table, the
/// points the wins at the country's win points and the draws bring, the
/// league's goals, the squad's strength as the save last stored it (club
/// +0x9c) and the season's result, kept within what the row can hold.
fn balance_row(team: &Team, main: i16, year: i16, win: i16) -> SeasonBalance {
    let class = if i16::from(team.country()) == main { team.level().min(2) } else { 0 };
    let [won, drawn, _] = team.record();
    SeasonBalance {
        year,
        league: class,
        place: team.table_place(),
        points: (i32::from(won) * i32::from(win) + i32::from(drawn)) as u8,
        goals: team.goals(),
        strength: team.squad_strength(),
        result: team.get::<i64>(PAST_RESULTS[0]).clamp(-MOST_RESULT, MOST_RESULT) as i32,
    }
}

/// The club's contracts that run by the season, each its years left in a
/// byte (club offsets): the main sponsor (+0x509), the boards' package
/// (+0x5a1), the fourteen boards one by one (+0x531, eight apart), the
/// shirt's (+0x5a9) and the television's (+0x5b1).
const CONTRACT_YEARS: [usize; 4] = [0x509, 0x5a1, 0x5a9, 0x5b1];
const BOARD_YEARS: usize = 0x531;
const BOARDS: usize = 14;
const BOARD_STRIDE: usize = 8;

/// The main sponsor's number, the logo's (`FUN_006960ed`'s file
/// `Banden/Kom%d.bmp`).
const SPONSOR_NUMBER: usize = 0x4ea;

/// The new season counts every club's contracts down a year, those of the
/// countries played (`FUN_0042b2fc` per club, `FUN_00716522` in each): a
/// contract with years left keeps one less, one with none stays at none. A
/// club that moves league — promoted or relegated (`FUN_0069a1e1`,
/// `FUN_0069a221`: the season flags 4 and 8) — loses them all, and a
/// moved human club with a sponsor has its trainer told of the
/// dissolution ([`SponsorEnded`]). The walk comes before the human's closing season is kept as its last
/// ([`crate::finances::keep_last_season`]), whose copy holds the years
/// already counted down. What the original does after the moved human's
/// message with its own league's clubs (`FUN_0069d930`,
/// `FUN_0069d9b5`) is not built; neither are the new contracts the
/// computer clubs sign afterwards nor the fallback sponsor a club without
/// one gets (`FUN_00673566`, `FUN_0071684e`).
pub fn count_down_contracts(records: &mut Records) -> Vec<SponsorEnded> {
    let mut told = Vec::new();
    for i in 0..records.teams.len() {
        let country = i16::from(records.teams[i].country());
        if country == 0 || !records.globals.played(country) {
            continue;
        }
        told.extend(count_down_club(&mut records.teams[i]));
    }
    told
}

/// One club's contracts a year down (`FUN_00716522`), with the moved
/// human club's message when it had a sponsor: the sponsor number
/// (club +0x4ea) above nought and one of its human bytes (club +0x8a,
/// +0x8b) standing.
fn count_down_club(team: &mut Team) -> Option<SponsorEnded> {
    let moved = team.get::<u16>(SEASON_FLAGS) & MOVED != 0;
    let fields = CONTRACT_YEARS.into_iter().chain((0..BOARDS).map(|k| BOARD_YEARS + k * BOARD_STRIDE));
    for at in fields {
        let years = club::<u8>(team, at);
        put::<u8>(team, at, if moved { 0 } else { years.saturating_sub(1) });
    }
    let humans = team.humans();
    if moved && club::<u16>(team, SPONSOR_NUMBER) > 0 && (humans[0] != 0 || humans[1] != 0) {
        return Some(SponsorEnded { manager: humans[0] });
    }
    None
}

/// A human club that moved league and had a sponsor: the original posts
/// message 0x10c to the club's trainer byte (`FUN_00650669`), and the
/// start dialog opens him dialog 21 on the dissolution of the sponsor
/// contract (`CMyStartDialog::FUN_00717a8e`), the man's name going into
/// its caption. The dialog takes its club from the man's record (+0x1e,
/// +0x20), not from the post.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SponsorEnded {
    /// The club's trainer number (club +0x8a), the post's man; nought
    /// when the club only names a manager, and the post then comes to
    /// nobody.
    pub manager: u8,
}

/// The new season's shirt numbers, for every club of the countries
/// played (`FUN_0042b424`'s `FUN_006d924a(club, 0, 0)`): of two players
/// sharing a number one loses it — the original's code takes it from the
/// stronger —; then (`FUN_006d947c`) the squad is ordered by position,
/// one to ten, and within one by strength, and each player without a
/// number takes the first free of his position's three
/// (`DAT_008a66ac`), the numbers others hold marked as the order reaches
/// them; whoever is left draws one to forty and takes the next free from
/// there. (Player +0x223, the object's +0x26; his position +0x21d.)
pub(crate) const SHIRT_CHOICES: [u8; 30] = [1, 21, 30, 5, 22, 23, 4, 6, 14, 2, 13, 15, 3, 12, 16, 8, 18, 25, 7, 17, 24, 19, 28, 27, 10, 26, 20, 9, 11, 29];
const SHIRT_DRAWN: u32 = 40;

pub fn number_shirts(records: &mut Records, random: &mut Random) {
    for i in 0..records.teams.len() {
        let country = i16::from(records.teams[i].country());
        if country == 0 || !records.globals.played(country) {
            continue;
        }
        renumber_shirts(records, i, false, random);
    }
}

/// One club's shirt numbers given out again (`FUN_006d924a(club, fresh,
/// 0)`): as [`number_shirts`] does it, or, fresh, every number taken
/// first and the squad numbered anew (the human club's way past
/// `FUN_006d9238`, which answers at once, changes nothing).
pub fn renumber_shirts(records: &mut Records, index: usize, fresh: bool, random: &mut Random) {
    let Some(team) = records.teams.get(index) else { return };
    let squad: Vec<usize> =
        team.players().into_iter().filter(|&id| id != 0 && usize::from(id) < records.players.len()).map(usize::from).collect();
    if fresh {
        for &id in &squad {
            records.players[id].put::<u8>(0x223, 0);
        }
    }
    number_squad(records, &squad, random);
}

fn number_squad(records: &mut Records, squad: &[usize], random: &mut Random) {
    let shirt = |r: &Records, id: usize| r.players[id].get::<u8>(0x223);
    let strength = |r: &Records, id: usize| r.players[id].strength();
    let position = |r: &Records, id: usize| r.players[id].positions()[0];
    for &a in squad {
        for &b in squad {
            if a != b && shirt(records, a) == shirt(records, b) {
                let loser = if strength(records, b) < strength(records, a) { a } else { b };
                records.players[loser].put::<u8>(0x223, 0);
            }
        }
    }
    let mut order: Vec<usize> = Vec::new();
    for pos in 1..=10u8 {
        let start = order.len();
        order.extend(squad.iter().copied().filter(|&id| position(records, id) == pos));
        for a in start..order.len() {
            for b in a + 1..order.len() {
                if strength(records, order[a]) < strength(records, order[b]) {
                    order.swap(a, b);
                }
            }
        }
    }
    let mut used = [false; 256];
    let (mut current, mut next) = (0u8, 0usize);
    for &id in &order {
        let pos = position(records, id);
        if pos != current {
            current = pos;
            next = 0;
        }
        let own = shirt(records, id);
        if own != 0 {
            used[usize::from(own)] = true;
            continue;
        }
        let choice = |k: usize| SHIRT_CHOICES[(usize::from(pos) - 1) * 3 + k];
        while next < 3 && used[usize::from(choice(next))] {
            next += 1;
        }
        if next < 3 {
            let n = choice(next);
            records.players[id].put::<u8>(0x223, n);
            used[usize::from(n)] = true;
            next += 1;
        }
    }
    for &id in squad {
        if shirt(records, id) != 0 {
            continue;
        }
        let mut n = random.below(SHIRT_DRAWN) as usize + 1;
        while n < used.len() - 1 && used[n] {
            n += 1;
        }
        records.players[id].put::<u8>(0x223, n as u8);
        used[n] = true;
    }
}

/// What the new season's first day clears of the season's bookings:
/// every club of the countries played — the main one and the more ones,
/// in every league; the human club waits for its own season start
/// ([`start_human_season`]) — stands with its two blocks of season fields
/// zeroed and with the first row of its ticket
/// sales plan copied down over the rest; the cash between the blocks
/// keeps what the season made (`FUN_0042b2fc` walks the countries'
/// clubs, `FUN_0042b424` reaches `FUN_0042b589`, and there
/// `FUN_00672839` clears), and the clubs the walk plans get their
/// season's sums and grades again (`plan_season`), every club its drawn
/// +0x1a4 (`clear_drawn`) and a planned one its season tickets' target
/// (`ticket_target`) and the European television's offer
/// (`draw_european_tv`). The class template's money the replica has not
/// built, so its clubs stand at nought there. The cycle reaches this from
/// [`open_season`].
pub fn clear_bookings(records: &mut Records, random: &mut Random) {
    let second = records.globals.seasons() > 1;
    let holders = records.block(HOLDERS).map(<[u8]>::to_vec).unwrap_or_default();
    for i in 0..records.teams.len() {
        let country = i16::from(records.teams[i].country());
        if country == 0 || !records.globals.played(country) {
            continue;
        }
        clear_club_bookings(records, i, second, &holders, None, random);
    }
    if !second {
        clear_kept_clubs(records, random);
    }
}

/// The new season's walk of the clubs (`FUN_0042b2fc`): the countries
/// played, the main one first, each club by its number
/// (`FUN_0042b3e0`), and every club whole before the next
/// (`FUN_0042b424`) — its contracts a year down ([`count_down_contracts`]),
/// its shirts numbered ([`number_shirts`]), and, unless a human runs it,
/// its bookings cleared and its season planned ([`clear_bookings`],
/// `FUN_0042b589`, opening with `FUN_00672839`). So one club's planning
/// draws come before the next club's shirt numbers. The first season's
/// kept countries close the walk. The clubs whose sponsor contracts the
/// move dissolved come back as messages ([`SponsorEnded`]).
pub fn walk_clubs(records: &mut Records, mood: Option<&MoodTables>, random: &mut Random) -> Vec<SponsorEnded> {
    let second = records.globals.seasons() > 1;
    let holders = records.block(HOLDERS).map(<[u8]>::to_vec).unwrap_or_default();
    let mut told = Vec::new();
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let Some(i) = records.team_index(country, number).filter(|&i| i < records.teams.len()) else { continue };
            told.extend(count_down_club(&mut records.teams[i]));
            renumber_shirts(records, i, false, random);
            clear_club_bookings(records, i, second, &holders, mood, random);
        }
    }
    if !second {
        clear_kept_clubs(records, random);
    }
    told
}

/// One club's bookings cleared and its season planned, as
/// [`clear_bookings`] says (`FUN_0042b589`); the bonuses it held before
/// the clearing (`local_51c`) go into the plan's rest's word on them
/// ([`bonus_morale`]).
fn clear_club_bookings(records: &mut Records, i: usize, second: bool, holders: &[u8], mood: Option<&MoodTables>, random: &mut Random) {
    {
        // A human club the walk passes by (`FUN_0042b424`: its +0x8b
        // stands): its season start clears and plans it
        // ([`start_human_season`]).
        if records.teams[i].humans()[1] != 0 {
            return;
        }
        let system = usize::from(records.countries.cup_system(usize::from(records.teams[i].country())));
        let old = Bonuses::of(&records.teams[i]);
        clear_club(&mut records.teams[i], (!second).then_some(system));
        plan_club(&mut records.teams[i], system);
        plan_staff(records, i);
        let skill = manager_skill(records, &records.teams[i]);
        clear_drawn(&mut records.teams[i], skill, random);
        clear_stadium(&mut records.teams[i], second, skill, random);
        if second {
            refund_promoted(records, i, random);
        }
        let carried = players_carried_on(records, &records.teams[i]);
        put::<i32>(&mut records.teams[i], 0x17c, carried);
        plan_bonuses(&mut records.teams[i], system);
        let bonuses = expected_bonuses(records, &records.teams[i]);
        put::<i32>(&mut records.teams[i], EXPECTED_BONUSES, bonuses);
        let first = usize::try_from(records.countries.first_team(usize::from(records.teams[i].country()))).unwrap_or(0);
        let held = holder(holders, records.teams[i].country(), i.wrapping_sub(first));
        if planned(&records.teams[i]) {
            insure_squad(records, i);
        }
        let cover = insurance(records, &records.teams[i]);
        let skill = manager_skill(records, &records.teams[i]);
        plan_season(&mut records.teams[i], second, held, cover);
        if planned(&records.teams[i]) {
            // The walk's order of draws (`FUN_0042b589`): the stadium's
            // tenths, the sponsors, the European television, +0x1a4's
            // fifty thousands, then the plan's rest (`FUN_00673566`).
            let tenths = random.below(2) as i32 + 7;
            let capacity = records
                .block(&format!("{STADIUMS}[{i}]"))
                .and_then(|b| b.get(STADIUM_CAPACITY..STADIUM_CAPACITY + 4))
                .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            sign_main_sponsor(&mut records.teams[i], system, skill, held, capacity, second, random);
            // The plan's sponsors take twelve months of perimeter
            // advertising beside (`FUN_0061ffe4`): in the first season by
            // the attendance plan at +0x120.
            let perimeter = crate::forecast::perimeter_by(records, i, &PERIMETER_PER_LEVEL);
            add(&mut records.teams[i], 0x1ec, perimeter.wrapping_mul(12));
            number_sponsor(&mut records.teams[i], system, random);
            sign_shirt(&mut records.teams[i], system, second, random);
            sign_boards(&mut records.teams[i], system, random);
            sign_television(&mut records.teams[i], system, second, random);
            draw_european_tv(&mut records.teams[i], random);
            let more = random.below(2) as i32;
            plan_drawn(&mut records.teams[i], skill, tenths, more);
            plan_price(&mut records.teams[i], system, random);
            if second {
                bonus_morale(records, i, old, mood, random);
            }
            plan_rest_drawn(&mut records.teams[i], random);
            // The plan's rest books the club's own stadium sum (+0x294)
            // with its reserve (team +0x873, `FUN_0063e7cf`) at the
            // reserve's +0x2c4; a reserve the walk clears after it loses
            // it again, and the walk of the played clubs books it once
            // more ([`walk_played_clubs`]). A link past the country's
            // clubs names an amateur club, whose record keeps no income.
            let reserve = records.teams[i].linked()[1];
            let (country, clubs) = (records.teams[i].country(), records.countries.team_count(usize::from(records.teams[i].country())));
            if reserve >= 0 && i32::from(reserve) < i32::from(clubs) {
                let own = club::<i32>(&records.teams[i], 0x294);
                if let Some(r) = records.team_mut(u16::from(country), reserve as u16) {
                    add(r, OTHER_INCOME, own);
                }
            }
            let target = ticket_target(records, &records.teams[i], system, capacity);
            put::<i32>(&mut records.teams[i], SEASON_TICKETS, target);
            // The plan's rest books them in the season's block
            // (`FUN_00673566`: +0x22c := +0x124).
            put::<i32>(&mut records.teams[i], SEASON_TICKETS_BOOKED, target);
        }
    }
}

/// Where Germany's promoted clubs come to fresh cash (`FUN_0042b589`,
/// 0x42b602): from its third level on.
const GERMANY: u8 = 14;
const GERMAN_REFUNDED_FROM: u8 = 2;
/// The fresh cash's unit (`DAT_00a3b37c`) and its draw: three to seven
/// of them.
const REFUND_UNIT: i32 = 100_000;
const REFUND_DRAW: u32 = 5;
const REFUND_LEAST: i32 = 3;

/// A promoted club in debt starts the season with fresh cash
/// (`FUN_0042b589` right after the clearing `FUN_00672839`, whose
/// drawn +0x1a4 still weighs the debt, a season
/// after the first, `DAT_00b5cbc8` over one): a club promoted (team
/// +0x110 bit 4, `FUN_0069a1e1`) whose level (+0x105) is, in Germany
/// (+0x104 14), the third or lower, elsewhere the word its country's
/// leagues count (`DAT_00ae60c4`), and whose cash (club +0x210, eight
/// bytes) has its high word below nought, has the cash put at a draw of
/// five plus three, times 100 000 (`FUN_0042b53c`, 0x42b567).
fn refund_promoted(records: &mut Records, i: usize, random: &mut Random) {
    let team = &records.teams[i];
    if team.get::<u16>(ACHIEVEMENTS) & PROMOTED == 0 {
        return;
    }
    let (country, level) = (team.country(), team.level());
    let refunded = if country == GERMANY {
        level >= GERMAN_REFUNDED_FROM
    } else {
        i16::from(level) == records.countries.leagues(usize::from(country))
    };
    if refunded && club::<i64>(team, CASH) < 0 {
        let cash = (random.below(REFUND_DRAW) as i32 + REFUND_LEAST).wrapping_mul(REFUND_UNIT);
        put::<i64>(&mut records.teams[i], CASH, i64::from(cash));
    }
}

/// A human club's season start (`CMyStartDialog::FUN_00671d57`, the
/// event 0x82 its manager gets after the walk), up to its talks: the
/// closing season kept as the last ([`crate::finances::keep_last_season_of`])
/// and the club cleared and planned as `FUN_006720d8` does it. The
/// clearing is the walk's (`FUN_00672839`, [`clear_club`] and
/// [`plan_club`]) with the human's own figures — the trainer's and the
/// manager's salaries his contract's pay for the months left
/// (`FUN_00620453`, `FUN_0062053b`: none for the manager who is only the
/// club's manager, status 3), his standing for the manager's skill
/// (`FUN_0040a0c5` → `FUN_006a61e5`) in the drawn +0x1a4 and +0x1b0, the
/// youths under contract's salaries at +0x188 (`FUN_00623118`) —; then,
/// a season after the first (+0x9e0), what the manager planned last
/// season comes back from the kept block: the four sums +0x19c to +0x1a8
/// (last +0x2a4 to +0x2b0), +0x18c (+0x294), the sponsor's rate (+0x504,
/// within 5 000 and 50 000), +0x1fc (+0x304), the staff's sums +0x15c to
/// +0x16c and +0x174 (+0x264 to +0x27c), +0x12c and +0x134 (+0x234,
/// +0x23c), the bytes +0x1f8 to +0x1fa (+0x300 to +0x302) with the
/// band's cost at +0x170, and of the four player bonuses each last
/// season's where both stand above nought; a co-trainer's (+0x84) and a
/// second coach's (+0x86) yearly salary at +0x15c and +0x160; a club
/// sharing its stadium nought at +0x1a8 and +0x18c; the season tickets'
/// target (`FUN_0067324c`); the plan's sums copied into the season's
/// block; the licence's caps (club +0x101: 4 the attendance and the
/// target at +0x5d9's thousands, 0x40 +0x17c at +0x5da's 100 000s, 0x20
/// +0x150 to nought); and the insurance at +0x194, the players' own and
/// the compulsory one, the fixed sum at +0x5e4 gone with +0x1fb.
/// Not built: the clearing's +0x164 to +0x16c, +0x19c and +0x1a0 of
/// their own (the last season's take their place a season after the
/// first) and the licence's conditions (`FUN_0069476e`, drawn for German
/// clubs). The season start's offers (`FUN_00715be2`) come before the
/// insurance ([`crate::start_offers::draw`]).
pub fn start_human_season(records: &mut Records, i: usize, random: &mut Random) {
    let Some(m) = manager_of(records, i) else { return };
    let second = records.globals.seasons() > 1;
    crate::finances::keep_last_season_of(records, m);
    let system = usize::from(records.countries.cup_system(usize::from(records.teams[i].country())));
    let skill = i64::from(records.managers[m].standing());
    clear_club(&mut records.teams[i], (!second).then_some(system));
    plan_club(&mut records.teams[i], system);
    human_staff(records, i, m);
    let carried = players_carried_on(records, &records.teams[i]);
    let youths = youth_salaries(records, &records.teams[i]);
    let watched = i32::from(crate::transfers::watch_count(records, m)) * WATCHED_UNIT;
    let team = &mut records.teams[i];
    put::<i32>(team, 0x174, watched);
    put::<i32>(team, 0x17c, carried);
    put::<i32>(team, 0x188, youths);
    clear_drawn(team, skill, random);
    plan_bonuses(team, system);
    clear_stadium(team, second, skill, random);
    let bonuses = expected_bonuses(records, &records.teams[i]);
    let team = &mut records.teams[i];
    put::<i32>(team, EXPECTED_BONUSES, bonuses);
    if team.get::<i8>(SHARED_AT) >= 0 {
        put::<i32>(team, 0x1a8, 0);
        put::<i32>(team, 0x18c, 0);
    }
    let extra = &records.extras[m];
    if extra.get::<i16>(crate::finances::HAS_LAST_SEASON) != 0 {
        let last = |at: usize| extra.get::<i32>(crate::finances::LAST_SEASON_BLOCK + at - CASH);
        let last_u8 = |at: usize| extra.get::<u8>(crate::finances::LAST_SEASON_BLOCK + at - CASH);
        let team = &mut records.teams[i];
        for (at, from) in [(0x19c, 0x2a4), (0x1a0, 0x2a8), (0x1a4, 0x2ac), (0x1a8, 0x2b0), (0x18c, 0x294)] {
            put::<i32>(team, at, last(from));
        }
        put::<i32>(team, SPONSOR_RATE, last(SPONSOR_RATE).clamp(SPONSOR_RATE_LEAST, SPONSOR_RATE_MOST));
        put::<u16>(team, 0x1fc, extra.get::<u16>(crate::finances::LAST_SEASON_BLOCK + 0x304 - CASH));
        for (at, from) in [(0x15c, 0x264), (0x160, 0x268), (0x164, 0x26c), (0x168, 0x270), (0x16c, 0x274), (0x174, 0x27c)] {
            put::<i32>(team, at, last(from));
        }
        put::<i32>(team, 0x12c, last(0x234));
        put::<i32>(team, 0x134, last(0x23c));
        for k in 0..3 {
            put::<u8>(team, 0x1f8 + k, last_u8(0x300 + k));
        }
        let band = usize::from(club::<u8>(team, 0x1f9));
        put::<i32>(team, 0x170, BAND_COSTS.get(band).copied().unwrap_or(0) * 1000);
        for k in 0..4 {
            let at = TITLE_BONUS + k * 4;
            let (now, then) = (club::<i32>(team, at), last(at));
            if now > 0 && then > 0 {
                put::<i32>(team, at, then);
            }
        }
    }
    let (co_trainer, second_coach) = (records.teams[i].co_trainer(), records.teams[i].second_coach());
    if co_trainer != 0 {
        let pay = person_salary(records, co_trainer);
        put::<i32>(&mut records.teams[i], 0x15c, pay);
    }
    if second_coach != 0 {
        let pay = other_person_salary(records, second_coach);
        put::<i32>(&mut records.teams[i], 0x160, pay);
    }
    if records.teams[i].get::<i8>(SHARED_AT) >= 0 {
        put::<i32>(&mut records.teams[i], 0x1a8, 0);
        put::<i32>(&mut records.teams[i], 0x18c, 0);
    }
    let capacity = stadium_capacity(records, i);
    let target = ticket_target(records, &records.teams[i], system, capacity);
    let team = &mut records.teams[i];
    put::<i32>(team, SEASON_TICKETS, target);
    for (at, from) in [
        (0x240, 0x138),
        (0x244, 0x13c),
        (0x258, 0x150),
        (0x248, 0x140),
        (0x24c, 0x144),
        (0x250, 0x148),
        (0x2ac, 0x1a4),
        (0x294, 0x18c),
        (0x2b0, 0x1a8),
        (0x2f4, 0x1ec),
        (0x2f8, 0x1f0),
        (0x2fc, 0x1f4),
    ] {
        let v = club::<i32>(team, from);
        put::<i32>(team, at, v);
    }
    let conditions = crate::licence::conditions(team);
    if conditions & crate::licence::SPECTATORS != 0 {
        let most = i32::from(club::<u8>(team, 0x5d9)) * 1000;
        for at in [0x120, SEASON_TICKETS] {
            let v = club::<i32>(team, at);
            put::<i32>(team, at, v.min(most));
        }
    }
    if conditions & crate::licence::SALARIES != 0 {
        let most = i32::from(club::<u16>(team, 0x5da)).wrapping_mul(100_000);
        let v = club::<i32>(team, 0x17c);
        put::<i32>(team, 0x17c, v.min(most));
    }
    if conditions & crate::licence::TRANSFER_SURPLUS != 0 {
        put::<i32>(team, 0x150, 0);
    }
    crate::start_offers::draw(records, i, system, second, skill, random);
    let cover = insurance(records, &records.teams[i]);
    let fixed = records.extras[m].get::<i32>(crate::finances::LAST_SEASON_BLOCK + FIXED_INSURANCE - CASH);
    let team = &mut records.teams[i];
    put::<i32>(team, 0x194, cover.extra.wrapping_add(cover.compulsory));
    let insured = club::<u8>(team, 0x1fb) >> 1;
    put::<u8>(team, 0x1fb, insured);
    if insured == 0 {
        put::<i32>(team, FIXED_INSURANCE, 0);
    } else {
        put::<i32>(team, 0x194, cover.compulsory.wrapping_add(fixed));
        put::<i32>(team, FIXED_INSURANCE, fixed);
    }
}

/// A club's two kits, home and away, four bytes each (team +0x114, the
/// club object's +0xe4 and +0xe8, `FUN_0063b75a`): the first byte's high
/// nibble the pattern, its low nibble and the fourth byte's the two
/// colours the comparisons read (`FUN_0075b5aa`). The preparation's
/// Trikots button alone writes them (`CVorbereitung::
/// OnClicked_IDC_SAISONS_EINST_TRIKOTS`).
pub(crate) const KITS_AT: usize = 0x114;

/// Which of the other kit's two colours each of a kit's two colours is
/// held against, a bit each, by the pattern (`DAT_008abd50`, laid out
/// [pattern][colour][other pattern]; the clash test `FUN_0075b5d1` reads
/// it too). The season start compares a kit with itself, so only the
/// diagonal counts here: one colour for patterns 0 and 5, both against
/// both for the others. The table holds ten patterns; past them nothing
/// is compared.
const KIT_COLOURS: [[u8; 2]; 10] =
    [[1, 0], [3, 3], [3, 3], [3, 3], [3, 3], [1, 0], [3, 3], [3, 3], [3, 3], [3, 3]];

/// What the fans think of a new home kit, and of a new away kit when
/// the home kit stayed (`FUN_00671d57`'s 0x19 and 10).
const NEW_HOME_KIT: i8 = 25;
const NEW_AWAY_KIT: i8 = 10;

/// The club's two kits as they stand.
pub fn kits(team: &Team) -> [[u8; 4]; 2] {
    std::array::from_fn(|k| std::array::from_fn(|b| team.get::<u8>(KITS_AT + k * 4 + b)))
}

/// Whether a kit stands as it stood (`CMyStartDialog::FUN_0075b6c0`): the
/// same pattern, and each colour the pattern's row marks equal to each
/// of the other kit's colours its bits name. With both bits set a colour
/// must equal both of the other's, so a two-coloured kit of those
/// patterns never counts as the same, unchanged or not.
pub fn same_kit(before: [u8; 4], now: [u8; 4]) -> bool {
    let pattern = before[0] >> 4;
    if pattern != now[0] >> 4 {
        return false;
    }
    let colours = |kit: [u8; 4]| [kit[0] & 0xf, kit[3] & 0xf];
    let (was, is) = (colours(before), colours(now));
    let rows = KIT_COLOURS.get(usize::from(pattern)).copied().unwrap_or([0, 0]);
    (0..2).all(|k| (0..2).all(|j| rows[k] & 1 << j == 0 || was[k] == is[j]))
}

/// The fans' word on the kits after a human's season start
/// (`FUN_00671d57` after `FUN_00673566`): the kits as they stood behind
/// the clearing (`FUN_006720d8`) held against the ones now — a home kit
/// not the same 25, else an away kit not the same 10 — go to his
/// popularity with the fans (`FUN_00418394(0, n, 0)`, the byte added
/// as a signed one and kept to 0..100, `FUN_004184d4`).
pub fn cheer_new_kits(records: &mut Records, i: usize, before: [[u8; 4]; 2]) {
    let now = kits(&records.teams[i]);
    let by = if !same_kit(before[0], now[0]) {
        NEW_HOME_KIT
    } else if !same_kit(before[1], now[1]) {
        NEW_AWAY_KIT
    } else {
        0
    };
    let Some(m) = manager_of(records, i) else { return };
    let manager = &mut records.managers[m];
    let [public, fans, media] = manager.popularity();
    let fans = (fans as i8).wrapping_add(by).clamp(0, 100) as u8;
    manager.set_popularity([public, fans, media]);
}

/// The human's season start after the talks and the preparation: the
/// plan's rest over what they set (`FUN_00673566` with the season block
/// as it stood before the start, the kept last season's): the ticket
/// rows' first price for all five; the plan's sponsors at +0x1ec
/// (`FUN_0061f483`: the main sponsor's money, +0x1fc times the rate, a
/// year of perimeter advertising — [`crate::forecast::perimeter`], by the
/// attendance plan before any home game) and its money booked at +0x2f4;
/// the boards' (+0x1f0, +0x2f8: the package or the single boards' sums,
/// `FUN_0061f4e6`), the television's (+0x1f4, +0x2fc, `FUN_0061f572`) and
/// the shirt's (+0x204, +0x30c, `FUN_0061f593`) sums; +0x200 from +0x308;
/// the merchandise's marketing man and buyer at +0x178 (240 000 and
/// 120 000, `FUN_006142e9`, `FUN_0061432c`); the sponsor's rate within
/// 5 000 and 50 000; the price at +0x4ec, drawn ([`plan_price`]); the
/// season tickets' target at +0x124 and +0x22c; +0x4fc drawn and the
/// class's millions at +0x500; the insurance (+0x194, +0x29c by +0x1fb;
/// the compulsory one for a German club); the staff's sums and hands
/// copied into the season's block, the watch list's cost at +0x27c
/// (`FUN_00418ce7`: ten thousand for each watched) and the running costs
/// at +0x280; +0x2ac, +0x294 and +0x2b0 from the plan; the reserve's
/// other income (+0x2c4) raised by +0x294 (`FUN_0063e7cf`); the bytes
/// +0x301 to +0x303; the grades' sum at +0x1b4 and +0x2bc; +0x9e4 drawn
/// from the attendance plan (`FUN_00717438`); the manager's youth marks
/// raised by the stadium's two sums in 100 000s (`FUN_006dd937`), the
/// reserve's league taken off; the season's result on the Kassenstand
/// curve (`FUN_00633c9b`); the grade's sum at +0x1ac by the manager's two
/// figures (`FUN_006231e0` over his +0x1f68, +0x1f6a); and his copy of
/// the club's money ([`keep_club_money`], `FUN_0078605e`). A season after
/// the first, before +0x4fc is drawn, the bonuses he set are held against
/// those of the kept block ([`bonus_morale`]). Not built: the sponsor a
/// club without one falls back on (`FUN_0071684e`, whose money the season
/// start's offers set).
pub fn finish_human_season(
    records: &mut Records,
    i: usize,
    random: &mut Random,
    tables: Option<&crate::forecast::ForecastTables>,
    mood: Option<&MoodTables>,
) {
    let Some(m) = manager_of(records, i) else { return };
    let system = usize::from(records.countries.cup_system(usize::from(records.teams[i].country())));
    let perimeter = tables.map_or(0, |t| crate::forecast::perimeter(records, i, t));
    let slot = usize::from(records.teams[i].human()).checked_sub(1);
    let range = crate::merchandise::Range::of(records, &records.teams[i]);
    let team = &mut records.teams[i];
    for &at in &PLAN_ROWS {
        let row = club::<i16>(team, at);
        for c in 1..5 {
            put::<i16>(team, at + c * 2, row);
        }
    }
    let signed = club::<u8>(team, SPONSOR) != 0;
    let money = if signed { club::<i32>(team, 0x510) } else { 0 };
    let rate = i32::from(club::<u16>(team, 0x1fc) as i16).wrapping_mul(club::<i32>(team, SPONSOR_RATE));
    put::<i32>(team, 0x1ec, money.wrapping_add(rate).wrapping_add(perimeter.wrapping_mul(12)));
    if signed {
        let v = club::<i32>(team, 0x510);
        put::<i32>(team, SPONSOR_MONEY, v);
    }
    let boards = if club::<u8>(team, 0x5a1) == 0 {
        (0..BOARDS).fold(0i32, |s, k| {
            let at = BOARD_YEARS + k * BOARD_STRIDE;
            if club::<u8>(team, at) == 0 {
                s
            } else {
                s.wrapping_add(club::<i32>(team, at + 3).wrapping_mul(i32::from(club::<u8>(team, at + 1))))
            }
        })
    } else {
        club::<i32>(team, 0x5a4)
    };
    put::<i32>(team, 0x1f0, boards);
    put::<i32>(team, SPONSOR_EXTRA, boards);
    let tv = if club::<u8>(team, 0x5b1) == 0 { 0 } else { club::<i32>(team, 0x5b4) };
    put::<i32>(team, 0x1f4, tv);
    put::<i32>(team, SPONSOR_EVENTS, tv);
    let v = club::<i32>(team, 0x308);
    put::<i32>(team, 0x200, v);
    for (on, cost) in [(range.as_ref().is_some_and(|r| r.marketing()), MARKETING_COST), (range.as_ref().is_some_and(|r| r.buyer()), BUYER_COST)] {
        if on {
            for at in [0x280, 0x178] {
                let v = club::<i32>(team, at);
                put::<i32>(team, at, v.wrapping_add(cost));
            }
        }
    }
    let shirt = if club::<u8>(team, 0x5a9) == 0 { club::<i32>(team, 0x204) } else { club::<i32>(team, 0x5ac) };
    put::<i32>(team, 0x204, shirt);
    if club::<u8>(team, 0x5a9) != 0 {
        let v = club::<i32>(team, 0x5ac);
        put::<i32>(team, 0x30c, v);
    }
    let rate = club::<i32>(team, SPONSOR_RATE).clamp(SPONSOR_RATE_LEAST, SPONSOR_RATE_MOST);
    put::<i32>(team, SPONSOR_RATE, rate);
    plan_price(team, system, random);
    let capacity = stadium_capacity(records, i);
    let target = ticket_target(records, &records.teams[i], system, capacity);
    put::<i32>(&mut records.teams[i], SEASON_TICKETS, target);
    if records.globals.seasons() > 1
        && let Some(old) = records.extras.get(m).map(Bonuses::kept)
    {
        bonus_morale(records, i, old, mood, random);
    }
    let team = &mut records.teams[i];
    put::<u16>(team, 0x4fc, random.below(6) as u16 * 5);
    let class = i32::from(team.get::<u8>(CLUB_CLASS));
    put::<i32>(team, 0x500, (class * 4 + 4) * 1_000_000);
    put::<i32>(team, 0x22c, target);
    let cover = insurance(records, &records.teams[i]);
    let team = &mut records.teams[i];
    let insured = club::<u8>(team, 0x1fb);
    put::<u8>(team, 0x303, insured);
    if insured == 0 {
        put::<i32>(team, 0x194, cover.extra);
        put::<i32>(team, 0x29c, 0);
    } else {
        let fixed = club::<i32>(team, FIXED_INSURANCE);
        put::<i32>(team, 0x194, fixed);
        put::<i32>(team, 0x29c, fixed);
    }
    let v = club::<i32>(team, 0x194);
    put::<i32>(team, 0x194, v.wrapping_add(cover.compulsory));
    let b = club::<u8>(team, 0x1f8);
    put::<u8>(team, 0x300, b);
    for k in 0..4 {
        let v = club::<i32>(team, 0x164 + k * 4);
        put::<i32>(team, 0x26c + k * 4, v);
    }
    let watched = slot.map_or(0, |s| i32::from(crate::transfers::watch_count(records, s))) * WATCHED_UNIT;
    let team = &mut records.teams[i];
    put::<i32>(team, 0x27c, watched);
    let running = (0..4).fold(0i32, |s, k| s.wrapping_add(club::<i32>(team, 0x164 + k * 4)));
    let hands = HAND_COST.wrapping_mul(i32::from(club::<u8>(team, 0x300)));
    put::<i32>(team, 0x280, running.wrapping_add(hands).wrapping_add(watched));
    for (at, from) in [(0x2ac, 0x1a4), (0x294, 0x18c), (0x2b0, 0x1a8)] {
        let v = club::<i32>(team, from);
        put::<i32>(team, at, v);
    }
    // The reserve (`FUN_0063e7cf`, the record's second link): one of the
    // country's clubs takes the stadium's own sum into its other income;
    // a link past them names an amateur club, which keeps no income and
    // plays below the tenth level.
    let (country, clubs) = (team.country(), records.countries.team_count(usize::from(team.country())).max(0));
    let reserve = u16::try_from(records.teams[i].linked()[1]).ok();
    let own = club::<i32>(&records.teams[i], 0x294);
    let listed = reserve.filter(|&n| i32::from(n) < i32::from(clubs));
    if let Some(r) = listed.and_then(|n| records.team_mut(u16::from(country), n)) {
        let income = club::<i32>(r, OTHER_INCOME);
        put::<i32>(r, OTHER_INCOME, income.wrapping_add(own));
    }
    let reserve_level =
        reserve.map(|n| listed.and_then(|_| records.team(u16::from(country), n)).map_or(AMATEUR_LEVEL, |r| r.level()));
    let team = &mut records.teams[i];
    for k in 1..4 {
        let b = club::<u8>(team, 0x1f8 + k);
        put::<u8>(team, 0x300 + k, b);
    }
    let row = |table: &[i32; 4], at: usize| table.get(usize::from(club::<u8>(team, at))).copied().unwrap_or(0);
    let grades = row(&GRADE_TENS, 0x5e1) * 10_000 + row(&GRADE_HUNDREDS, 0x5e2) * 100_000;
    put::<i32>(team, 0x1b4, grades);
    put::<i32>(team, 0x2bc, grades);
    plan_rest_drawn(team, random);
    let (own, other) = (club::<i32>(team, 0x18c), club::<i32>(team, 0x1a8));
    let own = match (reserve_level, team.level()) {
        (Some(r), 0) => own.wrapping_sub(if r < AMATEUR_LEVEL { 5_000_000 } else { 3_000_000 }),
        (Some(r), 1) => own.wrapping_sub(if r < AMATEUR_LEVEL { 1_000_000 } else { 500_000 }),
        _ => own,
    };
    let marks = ((own.wrapping_add(other)) / 100_000) as i16;
    let result = booked_result(&records.teams[i]) as i32;
    let grade = usize::from(club::<u8>(&records.teams[i], 0x5e0));
    let manager = &mut records.managers[m];
    manager.set_youth_marks(manager.youth_marks().wrapping_add(i32::from(marks)));
    let (statistics, computers) = (i32::from(manager.get::<i16>(GRADE_COUNTS)), i32::from(manager.get::<i16>(GRADE_COUNTS + 2)));
    if let Some(extra) = records.extras.get_mut(m) {
        extra.add_cash_week(result);
    }
    let (a, b) = GRADE_PAIRS.get(grade).copied().unwrap_or((0, 0));
    put::<i32>(&mut records.teams[i], 0x1ac, (statistics * a + computers * b) * 1000);
    keep_club_money(records);
}

/// What the human's own season start reads beside the walk's: the
/// sponsor's rate and its bounds (club +0x504, `DAT_00a3b3cc`,
/// `DAT_00a3b38c`), the fixed insurance (+0x5e4), what a watched player
/// costs (`DAT_00a3b3bc`), the merchandise's marketing man and buyer
/// (`DAT_00a3b368`, `DAT_00a3b378`), the manager's two figures the
/// grade's sum goes by (his record's +0x1f68, +0x1f6a; the manager
/// object's +0x17e0, +0x17e2) and the youths' salary unit.
const SPONSOR_RATE: usize = 0x504;
const SPONSOR_RATE_LEAST: i32 = 5_000;
const SPONSOR_RATE_MOST: i32 = 50_000;
const FIXED_INSURANCE: usize = 0x5e4;
const WATCHED_UNIT: i32 = 10_000;
const MARKETING_COST: i32 = 240_000;
const BUYER_COST: i32 = 120_000;
const GRADE_COUNTS: usize = 0x1f68;
const YOUTH_SALARY_UNIT: i32 = 1000;
/// The first level of the amateurs, below the leagues.
const AMATEUR_LEVEL: u8 = 10;

/// The trainer's and the manager's salaries for what is left of the
/// season when a human runs the club (`FUN_00620453`, `FUN_0062053b`):
/// his contract's yearly pay (the manager's +0x15c, the object's +0x50)
/// in twelfths times the months left, its rest from July on; the
/// manager's none when he is only the club's manager (status 3). The
/// grade's sum at +0x1ac as the walk's ([`plan_staff`]).
fn human_staff(records: &mut Records, team: usize, m: usize) {
    let month = records.globals.get::<i16>(MONTH_AT);
    let left = MONTHS_LEFT.get(usize::try_from(month).unwrap_or(0)).copied().unwrap_or(0);
    let rest = |salary: i32| -> i32 {
        let tail = if month > FIRST_HALF { salary % 12 } else { 0 };
        (salary / 12).wrapping_mul(left).wrapping_add(tail)
    };
    let manager = &records.managers[m];
    let pay = manager.pay_fixed();
    let only_manager = manager.status() == MANAGER_ONLY;
    let [trainer, director] = records.teams[team].humans();
    let t = &mut records.teams[team];
    if trainer != 0 {
        put::<i32>(t, 0x158, rest(pay));
    }
    if director != 0 && !only_manager {
        put::<i32>(t, 0x154, rest(pay));
    }
    let grade = usize::from(club::<u8>(t, 0x5e0));
    let (a, b) = GRADE_PAIRS.get(grade).copied().unwrap_or((0, 0));
    put::<i32>(t, 0x1ac, (5 * a + b) * 1000);
}

/// A manager who is only the club's manager, not its trainer.
const MANAGER_ONLY: u8 = 3;

/// The yearly salary of a person (`FUN_006317c6`'s +0x10), and of one of
/// the second persons' table (`FUN_00631a0e`'s +0x10).
pub fn person_salary(records: &Records, id: i16) -> i32 {
    let Ok(id) = u16::try_from(id) else { return 0 };
    if id == 0 || id > LAST_PERSON {
        return 0;
    }
    records.persons.get(usize::from(id)).map_or(0, |p| p.get::<i32>(PERSON_SALARY))
}

pub fn other_person_salary(records: &Records, id: i16) -> i32 {
    let Ok(id) = u16::try_from(id) else { return 0 };
    if id == 0 || id > LAST_OTHER_PERSON {
        return 0;
    }
    records
        .block(&format!("{OTHER_PERSONS}[{id}]"))
        .and_then(|b| b.get(OTHER_PERSON_SALARY..OTHER_PERSON_SALARY + 4))
        .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// What the club's youths under contract earn, in thousands
/// (`FUN_00623118`, `FUN_0066af66`: each youth whose contract stands —
/// the object's +0x94 — with his salary, +0x88).
fn youth_salaries(records: &Records, team: &Team) -> i32 {
    let (ids, _) = crate::youth::youths(records, team.country(), u16::from(team.number()));
    ids.into_iter()
        .filter_map(|id| records.player(id))
        .filter(|p| crate::transfer_week::years_left(records, p) != 0)
        .fold(0i32, |s, p| s.wrapping_add(i32::from(p.salary())))
        .wrapping_mul(YOUTH_SALARY_UNIT)
}

/// The places of the club's stadium (its record's +0x3c), nought with none.
pub(crate) fn stadium_capacity(records: &Records, i: usize) -> i32 {
    records
        .block(&format!("{STADIUMS}[{i}]"))
        .and_then(|b| b.get(STADIUM_CAPACITY..STADIUM_CAPACITY + 4))
        .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The game's first season clears the clubs of the kept countries too
/// (`FUN_0042b2fc`'s last walk, `FUN_00673131` for each club of a country
/// of the second kind, `DAT_00ae61ae` = 2): both blocks of season fields
/// zeroed, the band at +0x1f9 one or two by a draw of two — two for a
/// club of class five or more (team +0x875, the object's +0x11e0) —,
/// +0x1fa nought, the ticket sales plan's five rows at the start's prices
/// (`DAT_00a3b424` thrice, `DAT_00a3b418`, `DAT_00a3b40c`,
/// `DAT_00a3b3fc` and `DAT_00a3b408`), +0x494 three and the discount at
/// +0x490 twenty.
const KEPT_KIND: u8 = 2;
const KEPT_ROWS: [i16; 4] = [15, 20, 40, 150];
const KEPT_494: u16 = 3;
const KEPT_DISCOUNT: u16 = 20;

fn clear_kept_clubs(records: &mut Records, random: &mut Random) {
    for c in 1..KEPT_COUNTRIES {
        if records.countries.kind(c) != KEPT_KIND {
            continue;
        }
        for n in 0..records.countries.team_count(c).max(0) {
            let Some(team) = records.team_mut(c as u16, n as u16) else { continue };
            for block in BOOKED_BLOCKS {
                for k in 0..BOOKED_LEN / 4 {
                    put::<u32>(team, block + k * 4, 0);
                }
            }
            let band = random.below(2) as u8 + 1;
            put::<u8>(team, 0x1f9, if team.get::<u8>(CLUB_CLASS) > 4 { 2 } else { band });
            put::<u8>(team, 0x1fa, 0);
            for (&at, &price) in PLAN_ROWS.iter().zip(&KEPT_ROWS) {
                for k in 0..5 {
                    put::<i16>(team, at + k * 2, price);
                }
            }
            put::<u16>(team, 0x494, KEPT_494);
            put::<u16>(team, TICKET_DISCOUNT_AT, KEPT_DISCOUNT);
        }
    }
}

/// What the original's walk sets up beside the clearing for each club it
/// plans (`FUN_0042b589`: a club below the tenth level whose +0x8b is
/// clear, so not the human's): the two sums of 25 000 for every band step
/// below the top (+0x19c, +0x1a0: 75 000 in the first league, 50 000 in
/// the second, 25 000 lower), 100 000 at +0x1b8, fifty at +0x5c4, the
/// grade at +0x5e0 by the league and the place (the first league four
/// less a tenth of the place, the second three less, lower two in the
/// top ten and one below), +0x5e1 to nought and +0x5e2 one for a top-ten
/// club of the first league (a club with no manager at +0x8a), +0x1b0 by
/// the league a season after the first (800 000, 450 000, 200 000) and
/// +0x1f8 one in the second league and in the first, two there for a
/// club of class five or more (team +0x875, the object's +0x11e0).
/// Its two sums from the season's flags: +0x12c 400 000, 200 000 or
/// 100 000 by the band (`DAT_008774c4` thousands), a million more for the
/// cup's winner (flag 0x1000); +0x130 five millions for the champion
/// (flag 1) or the Champions League's holder, else two millions for a
/// club in Europe (flag 0x4000), 1 200 000 more for the holder of the
/// first or second European cup (`FUN_0042419d` over `DAT_00ae6dd4`).
/// The squad's salaries stand at +0x17c (`FUN_0062023c`), +0x1fc at
/// twenty or +0x304's figure and +0x504 at 20 000 in the top three
/// leagues, 10 000 below (`FUN_00716a87`'s tail).
/// Measured on the pair: every one of the 147 clubs planned agrees. The
/// walk's drawn parts (the TV's and the boards' money, +0x18c, +0x1a8,
/// +0x1a4), the sponsors it signs (`FUN_00716a87`) and the first
/// season's +0x1b0 are not built.
const PLAN_STEP: i32 = 25_000;
const PLAN_1B8: i32 = 100_000;
const PLAN_5C4: u16 = 50;
const PLAN_1FC: u16 = 20;
const PLAN_RATE_TOP: i32 = 20_000;
const PLAN_RATE_LOW: i32 = 10_000;
const PLAN_1B0: [i32; 3] = [800_000, 450_000, 200_000];
const FIRST_PLAN_1B0: [i32; 3] = [400_000, 250_000, 100_000];
const FIRST_PLAN_1B0_PER: i32 = 20;
const CLUB_CLASS: usize = 0x875;
const HIGH_CLASS: u8 = 5;

const PLAN_12C: [i32; 3] = [400_000, 200_000, 100_000];
const PLAN_CUP_WINNER: i32 = 1_000_000;
const PLAN_CHAMPION: i32 = 5_000_000;
const PLAN_EUROPE: i32 = 2_000_000;
const PLAN_HOLDER: i32 = 1_200_000;
const CHAMPION_FLAG: u16 = 1;
const EUROPE_FLAG: u16 = 0x4000;
const CUP_WINNER_FLAG: u16 = 0x1000;
/// The holders of the European cups, a country byte and a club word in
/// each four (`DAT_00ae6dd4`).
const HOLDERS: &str = "0xae6dd4";

/// Which European cup's holder a club is, one to three, or nought
/// (`FUN_0042419d`).
fn holder(holders: &[u8], country: u8, number: usize) -> u8 {
    (0..3u8)
        .find(|&k| {
            let at = usize::from(k) * 4;
            holders.get(at) == Some(&country)
                && holders.get(at + 2..at + 4).map(|w| usize::from(u16::from_le_bytes([w[0], w[1]]))) == Some(number)
        })
        .map_or(0, |k| k + 1)
}

/// The staff's salaries for what is left of the season, which the
/// clearing plans again (`FUN_00672839`): the trainer's (team +0x9e) at
/// +0x158 (`FUN_00620453`), the manager-trainer's (+0x9c) — with none the
/// manager's (+0xa0) — at +0x154 (`FUN_0062053b`), the co-trainer's
/// (+0xa2) at +0x15c (`FUN_0062068a`) and the one of the second persons'
/// table (+0xa4, `FUN_00631a0e`) at +0x160 (`FUN_00620702`): the yearly
/// salary (the person's +0x30, `FUN_006317c6`) in twelfths times the
/// months left (`DAT_0089e220` by the month, `_DAT_00b5cbdc`), its rest
/// beside from July on; and the grade's sum at +0x1ac by the grade the
/// club held last season (`FUN_006231e0`). A human club the walk passes
/// by (its +0x8b stands); its season start plans them
/// ([`start_human_season`]).
pub(crate) const MONTHS_LEFT: [i32; 13] = [0, 6, 5, 4, 3, 2, 1, 12, 11, 10, 9, 8, 7];
pub(crate) const MONTH_AT: usize = 0xb5cbdc;
const PERSON_SALARY: usize = 0x30;
const FIRST_HALF: i16 = 6;
const OTHER_PERSONS: &str = "0xbe17f8";
const OTHER_PERSON_SALARY: usize = 0x10;
const LAST_OTHER_PERSON: u16 = 100;
const CO_TRAINER_AT: usize = 0xa2;
const OTHER_STAFF_AT: usize = 0xa4;

fn plan_staff(records: &mut Records, team: usize) {
    let month = records.globals.get::<i16>(MONTH_AT);
    let left = MONTHS_LEFT.get(usize::try_from(month).unwrap_or(0)).copied().unwrap_or(0);
    let rest = |salary: i32| -> i32 {
        let tail = if month > FIRST_HALF { salary % 12 } else { 0 };
        (salary / 12).wrapping_mul(left).wrapping_add(tail)
    };
    let person = |id: u16| -> i32 {
        if id == 0 || id > LAST_PERSON {
            return 0;
        }
        records.persons.get(usize::from(id)).map_or(0, |p| p.get::<i32>(PERSON_SALARY))
    };
    let other = |id: u16| -> i32 {
        if id == 0 || id > LAST_OTHER_PERSON {
            return 0;
        }
        records
            .block(&format!("{OTHER_PERSONS}[{id}]"))
            .and_then(|b| b.get(OTHER_PERSON_SALARY..OTHER_PERSON_SALARY + 4))
            .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let t = &records.teams[team];
    if t.humans() != [0, 0] {
        return;
    }
    let [manager_trainer, trainer, manager] = t.staff();
    let trainers = person(trainer);
    let managers = person(if manager_trainer == 0 { manager } else { manager_trainer });
    let co = person(t.get::<i16>(CO_TRAINER_AT).max(0) as u16);
    let more = other(t.get::<i16>(OTHER_STAFF_AT).max(0) as u16);
    let t = &mut records.teams[team];
    for (at, salary) in [(0x158, trainers), (0x154, managers), (0x15c, co), (0x160, more)] {
        put::<i32>(t, at, if salary == 0 { 0 } else { rest(salary) });
    }
    // The grade's sum (`FUN_006231e0(5, 1, grade)`): five of the first
    // and one of the second figure of `DAT_0089e45c`'s pair for the
    // grade the club still holds from last season, in thousands.
    let grade = usize::from(club::<u8>(t, 0x5e0));
    let (a, b) = GRADE_PAIRS.get(grade).copied().unwrap_or((0, 0));
    put::<i32>(t, 0x1ac, (5 * a + b) * 1000);
}

/// The grades' pairs the clearing reckons +0x1ac from (`DAT_0089e45c`).
const GRADE_PAIRS: [(i32, i32); 5] = [(10, 30), (15, 50), (20, 80), (30, 120), (50, 200)];

/// The walk's drawn sums (`FUN_0042b589`): a figure from the band's row
/// of `DAT_008774b0` — its first, the manager's skill (the person's
/// +0x25 of the manager-trainer or the manager, `FUN_0040a0c5`) times
/// its second, the cash in millions times its third, in thousands
/// (`FUN_0042b489`) —, kept within 50 000 and five millions; a club with
/// a stadium of its own (team +0x872 below nought, `FUN_0063e793`) puts
/// seven or eight tenths of it drawn at +0x18c and the rest at +0x1a8,
/// each down to fifty thousands and at least 50 000, the first league's
/// +0x1a8 at least 750 000; a sharing club nought at both. +0x1a4 is the
/// figure down to fifty thousands and drawn 50 000 more, at least 50 000.
/// The plan's rest copies them to +0x294, +0x2b0 and +0x2ac, and draws
/// +0x4fc, five times below six, beside the class's (team +0x875) four
/// millions and four more at +0x500. (The
/// landlord's share of a sharing club's and `FUN_006dd937` are not
/// built.) Measured on the original's first new-season day: all 144
/// clubs with their own stadium hold one of the two draws, the three
/// sharing ones nought.
const DRAWN_ROWS: [(i64, i64, i64); 3] = [(400, 50, 50), (250, 25, 25), (100, 15, 15)];
const DRAWN_LEAST: i32 = 50_000;
const DRAWN_MOST: i32 = 5_000_000;
const DRAWN_TOP_LEAST: i32 = 750_000;
const SKILL_AT: usize = 0x25;
const SHARED_AT: usize = 0x872;
const CASH_AT: usize = 0x210;

pub(crate) fn manager_skill(records: &Records, team: &Team) -> i64 {
    let [manager_trainer, _, manager] = team.staff();
    let id = if manager_trainer != 0 { manager_trainer } else { manager };
    if id == 0 || id > LAST_PERSON {
        return 0;
    }
    records.persons.get(usize::from(id)).map_or(0, |p| i64::from(p.get::<i8>(SKILL_AT)))
}

/// The figure as `FUN_0042b489` returns it, not yet kept within bounds.
fn raw_figure(team: &Team, skill: i64) -> i32 {
    let (first, per_skill, per_million) = DRAWN_ROWS[usize::from(team.level().min(2))];
    let millions = club::<i64>(team, CASH_AT) / 1_000_000;
    (millions.wrapping_mul(per_million) + first + skill * per_skill).wrapping_mul(1000) as i32
}

fn drawn_figure(team: &Team, skill: i64) -> i32 {
    raw_figure(team, skill).clamp(DRAWN_LEAST, DRAWN_MOST)
}

/// The sum the clearing itself draws at +0x1a4 for every club
/// (`FUN_00672839`, before the stadium's draws; a planned club has it
/// drawn again by the walk): the figure (`FUN_0042b489`, unbounded) down
/// to fifty thousands (`FUN_0067575a`), 50 000 more on a draw of two, at
/// least 50 000.
fn clear_drawn(team: &mut Team, skill: i64, random: &mut Random) {
    let figure = raw_figure(team, skill) / DRAWN_LEAST * DRAWN_LEAST;
    let v = figure.wrapping_add(random.below(2) as i32 * DRAWN_LEAST);
    put::<i32>(team, 0x1a4, v.max(DRAWN_LEAST));
}

fn plan_drawn(team: &mut Team, skill: i64, tenths: i32, more: i32) {
    let figure = drawn_figure(team, skill);
    let down = |v: i32| v / DRAWN_LEAST * DRAWN_LEAST;
    let (own, other) = if team.get::<i8>(SHARED_AT) < 0 {
        let own = down(figure * tenths / 10).max(DRAWN_LEAST);
        let mut other = down(figure * (10 - tenths) / 10).max(DRAWN_LEAST);
        if team.level() == 0 {
            other = other.max(DRAWN_TOP_LEAST);
        }
        (own, other)
    } else {
        (0, 0)
    };
    put::<i32>(team, 0x18c, own);
    put::<i32>(team, 0x1a8, other);
    let more = (down(figure) + more * DRAWN_LEAST).max(DRAWN_LEAST);
    put::<i32>(team, 0x1a4, more);
    put::<i32>(team, 0x294, own);
    put::<i32>(team, 0x2b0, other);
    put::<i32>(team, 0x2ac, more);
    let class = i32::from(team.get::<u8>(CLUB_CLASS));
    put::<i32>(team, 0x500, (class * 4 + 4) * 1_000_000);
}

/// The plan's rest's own draws after the price (`FUN_00673566`): five
/// times a draw below six at +0x4fc, and +0x9e4 (`FUN_00717438`) ninety
/// and a draw below 21 hundredths of the season tickets' plan at +0x120.
/// The club's +0x9e4 the team record does not keep (the first-turn dump
/// holds none of the 71 planned clubs' figures anywhere in it; its
/// +0x36c is another field), so only its draw is made.
fn plan_rest_drawn(team: &mut Team, random: &mut Random) {
    put::<u16>(team, 0x4fc, random.below(6) as u16 * 5);
    random.below(21);
}

/// The team bonuses as the plan's rest holds them against last season's
/// (`FUN_00673566`, its `param_2` the copy of the season block at +0x210
/// taken before the clearing): the five rows at +0x5ba, the away
/// surcharge at +0x5c4 and the four sums from +0x5c8 to +0x5d4.
#[derive(Clone, Copy)]
pub(crate) struct Bonuses {
    rows: [i32; 5],
    away: i32,
    sums: [i32; 4],
}

const SEASON_BLOCK_AT: usize = 0x210;
const AWAY_SURCHARGE_AT: usize = 0x5c4;

impl Bonuses {
    /// As the club holds them now.
    pub(crate) fn of(team: &Team) -> Self {
        Self::read(|at, wide| if wide { club::<i32>(team, at) } else { i32::from(club::<u16>(team, at)) })
    }

    /// As a human's season start kept them with the closing season's
    /// block ([`crate::finances::keep_last_season_of`]).
    fn kept(extra: &crate::records::Extra) -> Self {
        Self::read(|at, wide| {
            let at = crate::finances::LAST_SEASON_BLOCK + at - SEASON_BLOCK_AT;
            if wide { extra.get::<i32>(at) } else { i32::from(extra.get::<u16>(at)) }
        })
    }

    fn read(field: impl Fn(usize, bool) -> i32) -> Self {
        Self {
            rows: std::array::from_fn(|k| field(BONUS_ROWS_AT + 2 * k, false)),
            away: i32::from(field(AWAY_SURCHARGE_AT, false) as i16),
            sums: [TITLE_BONUS, EUROPE_BONUS, PROMOTED_BONUS, LAST_BONUS].map(|at| field(at, true)),
        }
    }
}

/// What a rise in the bonuses is counted in (`DAT_00a3b3f4`, 200, for a
/// man's mind; `DAT_00a3b3dc`, 2 000, for the team's mood), and a cut
/// (`DAT_00a3b3fc`, 100; `DAT_00a3b3e4`, 1 000).
const RISE_UNITS: (i32, i32) = (200, 2_000);
const CUT_UNITS: (i32, i32) = (100, 1_000);
/// The four sums count in fiftieths of the rows' units.
const SUMS_DIVISOR: i32 = 50;
/// Each row at least this (`DAT_00a3b3e4`) for a higher surcharge to please.
const ROW_LEAST: i32 = 1_000;
/// The chance in a hundred that a step of the surcharge reaches a man.
const SURCHARGE_CHANCE: u32 = 60;
const SURCHARGE_CUT: i32 = -5;
const SURCHARGE_RISE: i32 = 3;
/// His contentment with the club (`FUN_00700d27`, the record's +0x291).
const WITH_CLUB: usize = 2;
/// The reasons a rise and a cut give the men drawn (`FUN_00770800`).
const PLEASED_BY_BONUSES: u32 = 0x20000;
const CUT_BONUSES: u32 = 0x4;

/// One man of the club's squad (club +0xb50 by a draw below +0xe2).
fn drawn_man(records: &Records, i: usize, random: &mut Random) -> Option<u16> {
    let squad = records.teams[i].players();
    let k = random.below(squad.len() as u32) as usize;
    squad.get(k).copied()
}

/// The plan's rest's word on the bonuses (`FUN_00673566` from 0x673914, a
/// season after the first): the rows' change, then the surcharge — each
/// point lower a draw of a hundred, below sixty a man five less content
/// with the club; higher, with all five rows at a thousand or more, half
/// the points so drawn for three more —, then the title's and +0x5d0's
/// sums for a first-league club not promoted, the European place's for a
/// club below the first league or in the second not relegated, and
/// +0x5d4's for a promoted club or a target above eight, each in
/// fiftieths ([`bonus_change`]).
fn bonus_morale(records: &mut Records, i: usize, old: Bonuses, tables: Option<&MoodTables>, random: &mut Random) {
    let new = Bonuses::of(&records.teams[i]);
    let rows = (0..5).fold(0i32, |s, k| s.wrapping_add(new.rows[k] - old.rows[k]));
    bonus_change(records, i, rows, 1, tables, random);
    let lower = old.away - new.away;
    let (steps, by) = if lower > 0 {
        (lower, SURCHARGE_CUT)
    } else if new.rows.iter().all(|&r| r >= ROW_LEAST) {
        (-(lower / 2), SURCHARGE_RISE)
    } else {
        (0, 0)
    };
    for _ in 0..steps {
        if random.below(100) < SURCHARGE_CHANCE
            && let Some(id) = drawn_man(records, i, random)
            && let Some(r) = records.player_mut(id)
        {
            crate::mood::change(r, WITH_CLUB, by);
        }
    }
    let team = &records.teams[i];
    let (level, achieved, target) = (team.level(), team.get::<u16>(ACHIEVEMENTS), team.get::<i8>(crate::finances::TARGET));
    let (promoted, relegated) = (achieved & PROMOTED != 0, achieved & RELEGATED != 0);
    let sum = |k: usize| new.sums[k].wrapping_sub(old.sums[k]);
    if level == 0 && !promoted {
        bonus_change(records, i, sum(0), SUMS_DIVISOR, tables, random);
        bonus_change(records, i, sum(2), SUMS_DIVISOR, tables, random);
    }
    if level > 1 || (level == 1 && !relegated) {
        bonus_change(records, i, sum(1), SUMS_DIVISOR, tables, random);
    }
    if promoted || target > 8 {
        bonus_change(records, i, sum(3), SUMS_DIVISOR, tables, random);
    }
}

/// One change of the bonuses as the squad takes it (`FUN_00673fda`): a
/// rise in 200s over the divisor so many men drawn, each one to three
/// more content with the club, then the team's mood ten up for each
/// 2 000 (`FUN_007147ce`) and as many men drawn pleased by it (reason
/// 0x20000); a cut the same in 100s and 1 000s, one to three less, the
/// mood down and the reason 4.
fn bonus_change(records: &mut Records, i: usize, change: i32, divisor: i32, tables: Option<&MoodTables>, random: &mut Random) {
    if change == 0 {
        return;
    }
    let rise = change > 0;
    let ((mind, mood), reason) = if rise { (RISE_UNITS, PLEASED_BY_BONUSES) } else { (CUT_UNITS, CUT_BONUSES) };
    let men = (change / mind / divisor) as i16;
    for _ in 0..i32::from(men).abs() {
        let d = random.below(3) as i32;
        let by = if rise { d + 1 } else { -1 - d };
        if let Some(id) = drawn_man(records, i, random)
            && let Some(r) = records.player_mut(id)
        {
            crate::mood::change(r, WITH_CLUB, by);
        }
    }
    let steps = (change / mood / divisor) as i16;
    let team = &records.teams[i];
    let club = (u16::from(team.country()), u16::from(team.number()));
    crate::club_moves::mood(records, tables, club, i32::from(steps.wrapping_mul(10)));
    for _ in 0..i32::from(steps).abs() {
        if let Some(id) = drawn_man(records, i, random)
            && let (Some(tables), Some(r)) = (tables, records.player_mut(id))
        {
            tables.set_reasons(r, reason);
        }
    }
}

/// The main sponsor's offer the walk signs every planned club with
/// (`FUN_00716be0`, taken over by `FUN_00671bce` in `FUN_00716a87`), a
/// season after the first:
/// - the cut on relegation at +0x50a: ten times one more than a fifth of
///   the place (at most two) and a draw of two;
/// - its years at +0x509: one, two or three by a draw of a hundred (below
///   20, below 80, else), one more drawn of two for a champion or a
///   promoted club (flags 1, 4), of five for flag 0x10, of two for the
///   cup's winner, a European cup's holder or home gates above 40 000;
/// - its money at +0x510: 24 less the place in 100 000s, 400 000 and
///   the gates' fiftieth in 5 000s below the eighteenth place and not
///   promoted, else the gates' fifth in 300s and 300 000, at most 15
///   millions; two millions more for the champion, else 1 500 000 for
///   flag 0x40; a promoted club one million in the first league, 500 000
///   in the second; a fifth more for a club in Europe (0x4000);
/// - the extras for a title (+0x514, 9–12 × 250 000), a European place
///   (+0x518, first league 4–6 × 250 000), the cup's final (+0x51c, 6–8
///   × 200 000), a cup round (+0x520, 3–5 × 50 000) and +0x524 (first
///   league 6–9 × 500 000), all drawn;
/// - the attendance contract: the gates two thousand up in thousands at
///   +0x52c, within nine tenths of the stadium (+0x3c of its record; 500
///   with none), and its bonus at +0x528, the money's thousandths times
///   275, 300 or 325 drawn — both nought when no gate is asked;
///
/// then the seven sums in hundredths times the club's +0x10f (team
/// +0x138) twice over fifty and ninety, by the system's row of
/// `DAT_008a7aa8`; a drawn style takes three or six tenths of some of
/// them (`DAT_008a7af0`); each rounded by its size (`FUN_007169f0`) and
/// again, in hundredths times three for each of the manager's skill and
/// 150 (`FUN_00716a87`). The plan's rest books the money at +0x2f4 and
/// reckons the plan's sponsors at +0x1ec (`FUN_0061f483`). (The
/// offer's bytes +0x50b to +0x50d the original leaves as its stack held
/// them, so they are not written.) Measured on the original's first
/// new-season day: every planned club's fields are among their draws.
const STADIUM_CAPACITY: usize = 0x3c;
const SPONSOR_STYLES: [(usize, usize, i32); 3] = [(1, 6, 3), (0, 6, 6), (0, 1, 3)];

pub(crate) fn round_by_size(v: i32) -> i32 {
    let unit = if v < 10_000 {
        100
    } else if v < 100_000 {
        1_000
    } else if v < 1_000_000 {
        10_000
    } else if v < 10_000_000 {
        50_000
    } else {
        100_000
    };
    v / unit * unit
}

fn sign_main_sponsor(team: &mut Team, system: usize, skill: i64, held: u8, capacity: i32, second: bool, random: &mut Random) {
    let gates = expected_crowd(team, second);
    let offer = sponsor_offer(team, system, held, gates, capacity, second, random);
    let pull = skill * 3 + 150;
    for (k, &v) in offer.sums.iter().enumerate() {
        let scaled = (i64::from(v) / 100 * pull) as i32;
        put::<i32>(team, 0x510 + k * 4, round_by_size(scaled));
    }
    put::<u8>(team, 0x509, offer.years);
    put::<u8>(team, 0x50a, offer.cut);
    put::<i32>(team, 0x52c, offer.gate);
    let booked = club::<i32>(team, 0x510);
    put::<i32>(team, 0x2f4, booked);
    // The plan's sponsors (`FUN_0061f483`): the contract's money and
    // +0x1fc times the rate; twelve months of perimeter advertising
    // (`FUN_0061ffe4`) the walk adds.
    let rate = i32::from(club::<u16>(team, 0x1fc) as i16).wrapping_mul(club::<i32>(team, 0x504));
    put::<i32>(team, 0x1ec, if offer.years != 0 { booked } else { 0 }.wrapping_add(rate));
}

/// A main sponsor's offer (`FUN_00716be0`) for the crowd it goes by
/// (`gates`), the club holding the European cup `held` and a stadium of
/// `capacity` places: the years, the cut, the seven sums each rounded by
/// its size and the gate, as above.
pub(crate) fn sponsor_offer(team: &Team, system: usize, held: u8, gates: i32, capacity: i32, second: bool, random: &mut Random) -> crate::start_offers::SponsorOffer {
    let level = team.level();
    let place = i32::from(team.league_place());
    let flags = team.get::<u16>(FLAGS_AT);
    let promoted = flags & 4 != 0;
    let cut = ((place / 5).min(2) + 1 + random.below(2) as i32) * 10;
    let mut years: u8 = match random.below(100) {
        0..20 => 1,
        20..80 => 2,
        _ => 3,
    };
    if (flags & CHAMPION_FLAG != 0 || promoted) && random.below(2) != 0 {
        years += 1;
    }
    if flags & 0x10 != 0 && random.below(5) == 0 {
        years += 1;
    }
    if (flags & CUP_WINNER_FLAG != 0 || held != 0 || gates > 40_000) && random.below(2) != 0 {
        years += 1;
    }
    // The game's first season (`DAT_00b5cbc8` below two) has no gates
    // to go by: a draw of four on a base by the season's mark — the
    // title 2–5 × 500 000 over five millions, flag 0x40 2–5 × 400 000
    // over four, a European place (0x10) 9–12 × 300 000 over three,
    // else nine to twelve less the credit class (+0xec) × 200 000 over
    // 500 000.
    let mut money = if !second {
        let d = random.below(4) as i32;
        if flags & CHAMPION_FLAG != 0 {
            (d + 2) * 500_000 + 5_000_000
        } else if flags & 0x40 != 0 {
            (d + 2) * 400_000 + 4_000_000
        } else if flags & 0x10 != 0 {
            (d + 9) * 300_000 + 3_000_000
        } else {
            (d + 9 - i32::from(team.get::<u8>(PRICE_CLASS_AT))) * 200_000 + 500_000
        }
    } else {
        let mut money = if place < 18 && !promoted {
            (24 - place) * 100_000 + 400_000 + gates / 50 * 5_000
        } else {
            gates / 5 * 3_000 / 10 + 300_000
        };
        money = money.min(15_000_000);
        if flags & CHAMPION_FLAG != 0 {
            money += 2_000_000;
        } else if flags & 0x40 != 0 {
            money += 1_500_000;
        }
        if promoted {
            match level {
                0 => money += 1_000_000,
                1 => money += 500_000,
                _ => {}
            }
        }
        money
    };
    if flags & EUROPE_FLAG != 0 {
        money = money / 5 * 6;
    }
    let mut sums = [0i32; 7];
    sums[0] = money;
    sums[1] = (random.below(4) as i32 + 9) * 250_000;
    sums[2] = if level == 0 { (random.below(3) as i32 + 4) * 250_000 } else { 0 };
    sums[3] = (random.below(3) as i32 + 6) * 200_000;
    sums[4] = (random.below(3) as i32 + 3) * 50_000;
    sums[5] = if level == 0 { (random.below(4) as i32 + 6) * 500_000 } else { 0 };
    let mut gate = (gates + 2_000) / 1_000 * 1_000;
    sums[6] = money / 1_000 * (random.below(3) as i32 * 25 + 275);
    let held_most = ((f64::from(capacity) * 0.9) / 500.0 * 500.0) as i32;
    let held_most = if held_most == 0 { 500 } else { held_most };
    gate = gate.min(held_most);
    if gate < 1 {
        sums[6] = 0;
        gate = 0;
    }
    let figure = (i32::from(team.get::<u8>(0x138)) * 2 / 50 + 90) * BOARD_ROWS.get(system * 3 + usize::from(level.min(2))).copied().unwrap_or(0) / 100;
    for v in &mut sums {
        *v = *v / 100 * figure;
    }
    let (from, to, tenths) = SPONSOR_STYLES[random.below(3) as usize];
    for v in &mut sums[from..to] {
        *v = *v * tenths / 10;
    }
    crate::start_offers::SponsorOffer {
        years,
        cut: cut as u8,
        sums: sums.map(round_by_size),
        gate,
        ..Default::default()
    }
}

/// Which European cup's holder the club is, one to three, or nought
/// (`FUN_0042419d`).
pub(crate) fn holder_of(records: &Records, i: usize) -> u8 {
    let holders = records.block(HOLDERS).unwrap_or_default();
    let first = usize::try_from(records.countries.first_team(usize::from(records.teams[i].country()))).unwrap_or(0);
    holder(holders, records.teams[i].country(), i.wrapping_sub(first))
}

/// The main sponsor the walk signs a planned club with (`FUN_00716a87`):
/// its number at +0x4ea, drawn among the forty of the country's cup
/// system (`DAT_00ae5d0c`), from one. (The offer it signs, its years
/// and money, is not built.) Measured on the original's first new-season
/// day: all 147 planned clubs hold a number of their system's forty.
const SPONSORS_PER_SYSTEM: u32 = 40;

fn number_sponsor(team: &mut Team, system: usize, random: &mut Random) {
    let first = system as u32 * SPONSORS_PER_SYSTEM + 1;
    put::<u16>(team, 0x4ea, (first + random.below(SPONSORS_PER_SYSTEM)) as u16);
}

/// The plan's rest's figure at +0x4ec (`FUN_00673566`, read from its
/// x87 code): the league's row of `DAT_008a0278` (from the cup system's
/// start in `DAT_0089dd50`; two from the sixth level on) times eighteen
/// less club +0x10b (team +0x134) held within 5 and 18, times eight less
/// club +0xec (team +0x11c), in thousands, over the sponsor's rate
/// (+0x504) and times one less the rate's distance from 25 000 in fifty
/// thousands — cut to a whole short —, then drawn up to five more.
/// Measured on the original's first new-season day: all 147 planned
/// clubs lie within their five.
const PRICE_ROWS: [i32; 23] = [6, 4, 3, 3, 3, 3, 6, 4, 3, 2, 6, 3, 8, 3, 8, 3, 4, 5, 4, 3, 3, 5, 5];
const PRICE_ROWS_START: [usize; 8] = [0, 6, 10, 12, 14, 16, 17, 18];
const PRICE_LOW_LEAGUES: i32 = 2;
const PRICE_PLACE_AT: usize = 0x134;
const PRICE_CLASS_AT: usize = 0x11c;

fn price_base(team: &Team, system: usize) -> i32 {
    let level = usize::from(team.level());
    let row = if level >= 6 {
        PRICE_LOW_LEAGUES
    } else {
        PRICE_ROWS_START.get(system).and_then(|&s| PRICE_ROWS.get(s + level)).copied().unwrap_or(0)
    };
    let figure = (18 - i32::from(team.get::<u8>(PRICE_PLACE_AT))).clamp(5, 18);
    let class = 8 - i32::from(team.get::<u8>(PRICE_CLASS_AT));
    let rate = club::<i32>(team, 0x504);
    if rate == 0 {
        return 0;
    }
    let d = f64::from(row) * f64::from(figure) * f64::from(class) * 1000.0 / f64::from(rate);
    let off = f64::from(rate - PLAN_STEP) / f64::from(DRAWN_LEAST);
    i32::from(((1.0 - off) * d) as i32 as i16)
}

fn plan_price(team: &mut Team, system: usize, random: &mut Random) {
    let base = price_base(team, system);
    let drawn = base - 5 + random.below(11) as i32;
    put::<i32>(team, 0x4ec, drawn.max(base));
}

/// The boards' package the walk signs every planned club for a year
/// (`FUN_007176cf` → `FUN_0071774b`): its number at +0x5a0 drawn from one
/// to ten, its year at +0x5a1, its money at +0x5a4 — ten to thirteen
/// drawn, times 800 (`DAT_00a3b3e8`), times the cup system's row of
/// `DAT_008a7aa8` by the band —, which the plan's rest takes as the
/// boards' sum at +0x1f0 and +0x2f8 (`FUN_0061f4e6`). Measured on the
/// original's first new-season day: all 147 planned clubs hold a year's
/// package of their row's four sums.
pub(crate) const BOARD_ROWS: [i32; 24] = [140, 40, 25, 140, 40, 25, 120, 35, 15, 180, 50, 10, 160, 50, 10, 100, 35, 25, 100, 35, 25, 70, 35, 25];
const BOARD_UNIT: i32 = 800;

fn sign_boards(team: &mut Team, system: usize, random: &mut Random) {
    put::<u8>(team, 0x5a0, random.below(10) as u8 + 1);
    put::<u8>(team, 0x5a1, 1);
    let row = BOARD_ROWS.get(system * 3 + usize::from(team.level().min(2))).copied().unwrap_or(0);
    let money = (random.below(4) as i32 + 10) * BOARD_UNIT * row;
    put::<i32>(team, 0x5a4, money);
    put::<i32>(team, 0x1f0, money);
    put::<i32>(team, 0x2f8, money);
}

/// The television contract the walk signs every planned club anew
/// (`FUN_00717709` → `FUN_007174c2`): its number at +0x5b0 drawn from one
/// to ten, one or two years drawn at +0x5b1, its money at +0x5b4. In the
/// first league 32 less four for each step of club +0xec (team +0x11c)
/// and a draw below seven less it, in 70 000s, with two millions for the
/// champion (flag 1), else a million for flag 0x40, else 500 000 for
/// flag 0x10, else 100 000 for a club in Europe (0x4000), 200 000 more
/// when its home gates averaged above 30 000 (`FUN_00715b55`,
/// `FUN_00621143`), in hundredths times the cup system's first figure of
/// `DAT_008a7aa8`, down to ten thousands; in the second six and the draw
/// in 20 000s, lower two and the draw in 12 000s; and a step of 100 000,
/// 10 000 or 6 000 for each of +0xec below four. The plan's rest takes it
/// as the television's sum at +0x1f4 and +0x2fc (`FUN_0061f572`).
/// Measured on the original's first new-season day: all 147 planned
/// clubs hold one of their draws.
const TV_AVERAGE_HIGH: i32 = 30_000;

/// The home gates' average of last season (`FUN_00621143` past the
/// game's first season): their sum over the home games, 5000 without one.
pub fn home_average(team: &Team) -> i32 {
    let home = i32::from(team.get::<u16>(DIVISOR_AT) as i16);
    if home < 1 { NO_GATES_PLAN } else { team.get::<i32>(crate::statistics::GATES_SUM) / home }
}

/// The crowd the sponsors' offers go by (`FUN_00715b55`): in the game's
/// first season the league's figure (`DAT_008a7b04`: 30 000, 10 000,
/// 1 500 from the third level) and 500 for each step of the credit
/// class (+0xec) below seven; after it the home gates' average.
pub(crate) const FIRST_CROWDS: [i32; 3] = [30_000, 10_000, 1_500];
const FIRST_CROWD_STEP: i32 = 500;

fn expected_crowd(team: &Team, second: bool) -> i32 {
    if second {
        return home_average(team);
    }
    let level = usize::from(team.level().min(2));
    FIRST_CROWDS[level] + (7 - i32::from(team.get::<u8>(PRICE_CLASS_AT))) * FIRST_CROWD_STEP
}

fn sign_television(team: &mut Team, system: usize, second: bool, random: &mut Random) {
    put::<u8>(team, 0x5b0, random.below(10) as u8 + 1);
    let (years, money) = offer(team, system, expected_crowd(team, second), random);
    put::<u8>(team, 0x5b1, years);
    put::<i32>(team, 0x5b4, money);
    put::<i32>(team, 0x1f4, money);
    put::<i32>(team, 0x2fc, money);
}

/// The European television's offer the walk draws every planned club
/// after its sponsors (`FUN_005b9a2a`, the sums the season start's
/// European TV talks put before a human, `CDiVerhandlungenUefa`): over
/// the clearing's two millions (`FUN_00672839`), +0x5e8 3 500 000 and
/// +0x5ec 1 500 000 (f32 0x82e5b4, 0x82e5b0), each one hundredth more
/// for every step of a draw below eleven, down to hundred thousands and
/// then down to the 100 000 and 50 000 of `DAT_00a3b37c`, `DAT_00a3b38c`
/// (`FUN_0067575a`); +0x5f0 a draw below three. Measured on the
/// original's first new-season day: every planned club holds one of
/// them.
const EURO_TV_FIRST: f64 = 3_500_000.0;
const EURO_TV_SECOND: f64 = 1_500_000.0;
const EURO_TV_STEP: i32 = 100_000;
const EURO_TV_ROUND: [i32; 2] = [100_000, 50_000];

fn draw_european_tv(team: &mut Team, random: &mut Random) {
    let sum = |base: f64, random: &mut Random| {
        let v = ((f64::from(random.below(11)) / 100.0 + 1.0) * base) as i32;
        v / EURO_TV_STEP * EURO_TV_STEP
    };
    let first = sum(EURO_TV_FIRST, random);
    let second = sum(EURO_TV_SECOND, random);
    put::<i32>(team, 0x5e8, first / EURO_TV_ROUND[0] * EURO_TV_ROUND[0]);
    put::<i32>(team, 0x5ec, second / EURO_TV_ROUND[1] * EURO_TV_ROUND[1]);
    put::<u8>(team, 0x5f0, random.below(3) as u8);
}

/// The shirt's contract, signed the same way when the club has none left
/// (`FUN_00717462`: the offer first, then its number at +0x5a8 drawn from
/// one to ten, the money at +0x5a9/+0x5ac); the plan's rest takes a
/// running contract's money as the shirt's sum at +0x204 and +0x30c
/// (`FUN_0061f593`).
fn sign_shirt(team: &mut Team, system: usize, second: bool, random: &mut Random) {
    if club::<u8>(team, 0x5a9) == 0 {
        let (years, money) = offer(team, system, expected_crowd(team, second), random);
        put::<u8>(team, 0x5a9, years);
        put::<i32>(team, 0x5ac, money);
        put::<u8>(team, 0x5a8, random.below(10) as u8 + 1);
    }
    let money = club::<i32>(team, 0x5ac);
    put::<i32>(team, 0x204, money);
    put::<i32>(team, 0x30c, money);
}

/// A contract's offer (`FUN_007174c2`): its years and its money, for
/// the crowd it is reckoned by.
pub(crate) fn offer(team: &Team, system: usize, crowd: i32, random: &mut Random) -> (u8, i32) {
    let years = random.below(2) as u8 + 1;
    let class = i32::from(team.get::<u8>(PRICE_CLASS_AT));
    let span = 7 - class;
    let draw = if span > 0 { random.below(span as u32) as i32 } else { 0 };
    let flags = team.get::<u16>(FLAGS_AT);
    let (mut money, step) = match team.level() {
        0 => {
            let mut m = (32 - 4 * class + draw) * 70_000;
            m += if flags & CHAMPION_FLAG != 0 {
                2_000_000
            } else if flags & 0x40 != 0 {
                1_000_000
            } else if flags & 0x10 != 0 {
                500_000
            } else if flags & EUROPE_FLAG != 0 {
                100_000
            } else {
                0
            };
            if crowd > TV_AVERAGE_HIGH {
                m += 200_000;
            }
            let row = BOARD_ROWS.get(system * 3).copied().unwrap_or(0);
            (m / 100 * row / 10_000 * 10_000, 100_000)
        }
        1 => ((draw + 6) * 20_000, 10_000),
        _ => ((draw + 2) * 12_000, 6_000),
    };
    if class < 4 {
        money += (4 - class) * step;
    }
    (years, money)
}

/// The team bonuses the clearing plans for every club the walk passes
/// (`FUN_00672611`): five rows at +0x5ba — `DAT_008a047c`'s figures
/// (20, 15, 12, 10, 8) times ten (`DAT_00a3b420`) times the cup system's
/// figure for the band (`DAT_008a0368`, six to a system), kept to a word
/// and cut to hundreds —; from the first row the title's bonus at +0x5c8
/// (a hundred times) and a European place's at +0x5cc (fifty times) in
/// the first league, the promotion's at +0x5d0 (a hundred times) below
/// it, and the last one at +0x5d4 for a club placed fifteenth or lower
/// (75 times, at most 100 000); below the first league a club sharing
/// its stadium (team +0x872 not below nought, `FUN_0063e793`) has the
/// first three at nought. Measured on the original's first new-season
/// day: all 211 computer clubs agree.
const BONUS_FIGURES: [i32; 5] = [20, 15, 12, 10, 8];
const BONUS_SYSTEMS: [[i32; 3]; 8] = [[8, 3, 1], [8, 3, 1], [8, 3, 1], [10, 3, 1], [10, 3, 1], [6, 0, 0], [7, 0, 0], [5, 0, 0]];
const BONUS_ROWS_AT: usize = 0x5ba;
const DROP_PLACE: u8 = 15;
const DROP_MOST: i32 = 100_000;

fn plan_bonuses(team: &mut Team, system: usize) {
    let band = usize::from(team.level().min(2));
    let figure = BONUS_SYSTEMS.get(system).map_or(0, |r| r[band]);
    for (k, &f) in BONUS_FIGURES.iter().enumerate() {
        let row = ((f * 10 * figure) & 0xffff) / 100 * 100;
        put::<u16>(team, BONUS_ROWS_AT + 2 * k, row as u16);
    }
    let first = i32::from(club::<u16>(team, BONUS_ROWS_AT));
    let drop = if team.league_place() < DROP_PLACE { 0 } else { (first * 75).min(DROP_MOST) };
    let (title, europe, promotion) = if band == 0 {
        (first * 100, first * 50, 0)
    } else if team.get::<i8>(SHARED_AT) >= 0 {
        (0, 0, 0)
    } else {
        (0, 0, first * 100)
    };
    put::<i32>(team, TITLE_BONUS, title);
    put::<i32>(team, EUROPE_BONUS, europe);
    put::<i32>(team, PROMOTED_BONUS, promotion);
    put::<i32>(team, LAST_BONUS, drop);
}

/// The manager's skill the computer signs a human's main sponsor at
/// (`FUN_006741be`'s 5 to `FUN_00716a87`).
const LEFT_TALK_SKILL: i64 = 5;

/// The season start's talks a human manager left to the computer
/// (`CMyStartDialog::FUN_006741be`, which `FUN_00671d57` hands the ticks
/// of dialog 422 at `CSaisonstartVerhandlungen` +0xa08 … +0xa1c, in the
/// boxes' order of [`crate::finances::season_talks`]): each box left
/// unticked has the computer sign what the walk signs a planned club
/// with — the main sponsor where club +0x509 holds no years
/// (`FUN_00716a87` at a manager's skill of five: the offer, its number,
/// the sponsor's rate at +0x504 and +0x1fc), the boards where +0x5a1
/// holds none (`FUN_007176cf`), the team bonuses (`FUN_00672611`), the
/// merchandise where +0x5a9 holds none (`FUN_00717462`), the kit
/// supplier where +0x5b1 holds none (`FUN_00717709`) and for a club in
/// Europe (team +0x110 0x4000, `FUN_0069a2e5`) the European television's
/// offer (`FUN_005b9a2a`), booked at once where [`european_tv_booked`]
/// says so. The original passes the main sponsor's tick for the boards
/// as well (its +0xa0c is never read), so the boards follow that box.
/// Like the walk's, the signing here sets the plan's sums that go with
/// each contract, which the original's plan rest (`FUN_00673566`) reckons
/// after the preparation.
pub fn sign_left_talks(records: &mut Records, i: usize, ticked: [bool; 6], random: &mut Random) {
    let Some(team) = records.teams.get(i) else { return };
    let country = team.country();
    let system = usize::from(records.countries.cup_system(usize::from(country)));
    let first = usize::try_from(records.countries.first_team(usize::from(country))).unwrap_or(0);
    let holders = records.block(HOLDERS).map(<[u8]>::to_vec).unwrap_or_default();
    let held = holder(&holders, country, i.wrapping_sub(first));
    let capacity = records
        .block(&format!("{STADIUMS}[{i}]"))
        .and_then(|b| b.get(STADIUM_CAPACITY..STADIUM_CAPACITY + 4))
        .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let [sponsor, _boards, kit, bonuses, merchandise, television] = ticked;
    let team = &mut records.teams[i];
    if !sponsor && club::<u8>(team, 0x509) == 0 {
        // The rate and +0x1fc close `FUN_00716a87` and draw nothing; the
        // plan's sponsors reckoned from them follow the offer.
        put::<i32>(team, 0x504, if team.level() < 3 { PLAN_RATE_TOP } else { PLAN_RATE_LOW });
        let set = club::<u16>(team, 0x304);
        put::<u16>(team, 0x1fc, if set == 0 { PLAN_1FC } else { set });
        sign_main_sponsor(team, system, LEFT_TALK_SKILL, held, capacity, true, random);
        number_sponsor(team, system, random);
    }
    if !sponsor && club::<u8>(team, 0x5a1) == 0 {
        sign_boards(team, system, random);
    }
    if !bonuses {
        plan_bonuses(team, system);
    }
    if !merchandise && club::<u8>(team, 0x5a9) == 0 {
        sign_shirt(team, system, true, random);
    }
    if !kit && club::<u8>(team, 0x5b1) == 0 {
        sign_television(team, system, true, random);
    }
    if !television && team.get::<u16>(FLAGS_AT) & EUROPE_FLAG != 0 {
        draw_european_tv(team, random);
        book_european_tv(records, i);
    }
}

/// The European television's first sum (club +0x5e8) goes to the season's
/// television money, the plan's (+0x13c) and the booked (+0x244), and
/// leaves nought behind, where [`european_tv_booked`] says so
/// (`FUN_006741be`'s and `FUN_00671d57`'s tail after the talks).
pub fn book_european_tv(records: &mut Records, i: usize) {
    if !records.teams.get(i).is_some_and(|t| european_tv_booked(records, t)) {
        return;
    }
    let team = &mut records.teams[i];
    let first = club::<i32>(team, 0x5e8);
    for at in [0x13c, 0x244] {
        let v = club::<i32>(team, at);
        put::<i32>(team, at, v.wrapping_add(first));
    }
    put::<i32>(team, 0x5e8, 0);
}

/// One station's bid in the European television's talks with a human
/// (`CDiVerhandlungenUefa`, dialog 475, a 0x1c-byte part of it from
/// +0x2470 each): its fixed sum (+0x14) and its sum per home match
/// (+0x18) as they stand, and how far its patience has run (+0x10).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TvBid {
    pub fixed: i32,
    pub per_home: i32,
    pub strain: i32,
}

/// From this strain the station breaks the talks off (`FUN_005ba04d`).
pub const TV_PATIENCE: i32 = 15;
/// Which of the three offers each station makes, by a draw below six
/// (`DAT_0088c620`): 0 a fixed sum alone, 1 both, 2 a sum per home match
/// alone.
const TV_BID_KINDS: [[u8; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
/// The offers' sums (`FUN_005b9b1d`): eight tenths of these and one
/// hundredth more for every step of a draw below eleven, down to hundred
/// thousands (f32 0x81c088, 0x82e5bc, 0x82e5b4, 0x82e5b0, 0x82e5b8).
const TV_BID_FLOOR: f32 = 0.8;
const TV_FIXED_ALONE: f32 = 6_000_000.0;
const TV_FIXED: f32 = 3_500_000.0;
const TV_PER_HOME: f32 = 1_500_000.0;
const TV_PER_HOME_ALONE: f32 = 2_500_000.0;
/// What one round of bargaining raises both sums by: 1.1 and a draw
/// below fifteen in hundredths (f32 0x82e5c0).
const TV_RAISE: f32 = 1.1;

/// The three stations' first bids (`FUN_005ba500`): one draw below six
/// deals out the kinds, then each station draws its sums in turn.
pub fn tv_bids(random: &mut Random) -> [TvBid; 3] {
    let kinds = TV_BID_KINDS[random.below(6) as usize];
    let mut sum = |base: f32| {
        let v = ((f64::from(random.below(11)) / 100.0 + f64::from(TV_BID_FLOOR)) * f64::from(base)) as i32;
        v / EURO_TV_STEP * EURO_TV_STEP
    };
    kinds.map(|kind| match kind {
        0 => TvBid { fixed: sum(TV_FIXED_ALONE), ..TvBid::default() },
        1 => {
            let fixed = sum(TV_FIXED);
            TvBid { fixed, per_home: sum(TV_PER_HOME), strain: 0 }
        }
        _ => TvBid { per_home: sum(TV_PER_HOME_ALONE), ..TvBid::default() },
    })
}

/// One "Verhandeln" with a station (`FUN_005ba04d`): its strain grows by
/// one to five; still short of [`TV_PATIENCE`], it raises the sum per home
/// match and then the fixed sum by its own draw each. Whether it stays in
/// the talks.
pub fn tv_bargain(bid: &mut TvBid, random: &mut Random) -> bool {
    bid.strain += random.below(5) as i32 + 1;
    if bid.strain >= TV_PATIENCE {
        return false;
    }
    let mut raise = |v: i32| ((f64::from(random.below(15)) / 100.0 + f64::from(TV_RAISE)) * f64::from(v)) as i32;
    bid.per_home = raise(bid.per_home);
    bid.fixed = raise(bid.fixed);
    true
}

/// A bid's sums as the talks write and sign them: the fixed sum down to
/// hundred thousands, the one per home match to fifty thousands
/// (`DAT_00a3b37c`, `DAT_00a3b38c`).
pub fn tv_terms(bid: &TvBid) -> (i32, i32) {
    (bid.fixed / EURO_TV_ROUND[0] * EURO_TV_ROUND[0], bid.per_home / EURO_TV_ROUND[1] * EURO_TV_ROUND[1])
}

/// The station's bid signed (`FUN_005ba88c`): its sums go to the club's
/// +0x5e8 and +0x5ec, the station's place to +0x5f0.
pub fn sign_tv_bid(team: &mut Team, bid: &TvBid, station: u8) {
    let (fixed, per_home) = tv_terms(bid);
    put::<i32>(team, 0x5e8, fixed);
    put::<i32>(team, 0x5ec, per_home);
    put::<u8>(team, 0x5f0, station);
}

/// Whether the European television's first sum is booked at once
/// (`CMyStartDialog::FUN_00424e42(0x50000004)` → `FUN_00424a35` for id
/// 4, its kind 0x100): the Champions League's finder (`FUN_0042451e`)
/// missing the club or giving it -1, the UEFA cup's (`FUN_0042462b`)
/// giving it a round code checked against round one (the short at
/// 0x877280 for id 4) — out at -1 no, out later yes, in it yes unless
/// the UEFA cup's round (`DAT_00b5d166`) lies past one and the code is
/// not past it. A club in the Champions League (kind 0x400) is not. With
/// neither finder having it the original reads a third list through a
/// stray object (`FUN_004247f5` on its ECX), which is not followed: no.
const UEFA_FIRST_ROUND: i16 = 1;

pub fn european_tv_booked(records: &Records, team: &Team) -> bool {
    let Some([(champions, _), (uefa, _)]) = crate::opponent::europe_codes(records, team) else { return false };
    if champions != 0 && champions != -1 {
        return false;
    }
    if champions == 0 && uefa == 0 {
        return false;
    }
    if uefa < 0 {
        return !(uefa == -UEFA_FIRST_ROUND || -uefa < UEFA_FIRST_ROUND);
    }
    if UEFA_FIRST_ROUND < records.globals.uefa_round() { UEFA_FIRST_ROUND < uefa } else { true }
}

/// The players' pay the clearing carries into the plan at +0x17c
/// (`FUN_006202c1`, as [`crate::forecast`] reckons it): the pay booked —
/// nought, the bookings just cleared — and the squad's wage bill
/// ([`crate::finances::wage_bill`], `FUN_0062029e`, over a league of its
/// size) for the months left, at least the plan's players' sum, which
/// stands at nought then. A planned club has it overwritten by its
/// salaries; the amateurs keep it. Measured on the original's first
/// new-season day: all 64 amateur clubs agree.
fn players_carried_on(records: &Records, team: &Team) -> i32 {
    let month = records.globals.get::<i16>(MONTH_AT);
    let left = MONTHS_LEFT.get(usize::try_from(month).unwrap_or(0)).copied().unwrap_or(0);
    let bill = crate::finances::wage_bill(records, team, league_teams(records, team));
    let tail = if month > FIRST_HALF { bill % 12 } else { 0 };
    (bill / 12).wrapping_mul(left).wrapping_add(tail).max(0)
}

/// A club's league size as the original reads it (`FUN_00635a35`): its
/// league's clubs, eighteen from the sixth level on.
fn league_teams(records: &Records, team: &Team) -> i32 {
    let level = team.level();
    if level < 6 {
        crate::opponent::League::of(records, u16::from(team.country()), level).map_or(NO_LEAGUE_TEAMS, |l| l.teams() as i32)
    } else {
        NO_LEAGUE_TEAMS
    }
}

/// An amateur club's stadium sum at +0x1b0, which the clearing alone
/// sets (`FUN_00672839` a season after the first; a planned club has it
/// overwritten by its league's): 50 000 (`DAT_00a3b38c`) — its home gates'
/// share beside, nought for a club with no league games —, 5 000 less
/// (`DAT_00a3b3cc`) for each of the manager's skill (`FUN_0040a0c5`) a
/// draw of two lands, at least 25 000 (`DAT_00a3b3a4`). Measured on the
/// original's first new-season day: all 64 amateur clubs hold one of
/// their draws.
const AMATEUR_STADIUM: i32 = 50_000;
const AMATEUR_STADIUM_STEP: i32 = 5_000;
const AMATEUR_STADIUM_LEAST: i32 = 25_000;

fn clear_stadium(team: &mut Team, second: bool, skill: i64, random: &mut Random) {
    let level = team.level();
    let mut v = match (second, level) {
        (false, 0) => 800_000,
        (false, 1) => 450_000,
        (false, _) => 150_000,
        (true, 0) => 400_000,
        (true, 1) => 250_000,
        (true, _) => AMATEUR_STADIUM,
    };
    let step = match level {
        0 => 20_000,
        1 => 10_000,
        _ => AMATEUR_STADIUM_STEP,
    };
    for _ in 0..skill.max(0) {
        if random.below(2) != 0 {
            v -= step;
        }
    }
    put::<i32>(team, 0x1b0, v.max(AMATEUR_STADIUM_LEAST));
}

/// The team bonuses the season is expected to cost, which the clearing
/// plans at +0x180 (`FUN_0061f64f(club, 0)`): the matches the board's
/// goal (team +0x135, the object's +0x10c) expects won —
/// `DAT_008a532c`'s first figure and its second for each club of the
/// league above ten (`FUN_006a2849`; a league's size by `FUN_00635a35`,
/// 18 from the sixth level on) — times fourteen times the bonus rows the
/// goal picks (`DAT_008911f8`: the first two, three in a row from the
/// next, or the last two, averaged), raised by +0x5c4 in three hundredths
/// (as it stands before the plan sets it); the title's and a European
/// place's bonus for each of the squad in the first league by the goal,
/// the promotion's below it for a club with a stadium of its own, the
/// last one's for each; and the squad's appearance bonuses (player
/// +0x152) over the season's matchdays, fourteen hundreds each. Measured
/// on the original's first new-season day: all 211 computer clubs agree.
const EXPECTED_BONUSES: usize = 0x180;
const GOAL_ROWS: [usize; 12] = [0, 1, 1, 1, 2, 2, 3, 3, 3, 3, 4, 4];
const GOAL_WINS: [(i32, i32); 12] = [(66, 5), (60, 4), (60, 4), (56, 4), (52, 4), (48, 3), (48, 3), (46, 3), (44, 3), (40, 2), (38, 2), (10, 1)];
const BOARD_GOAL_AT: usize = 0x135;
const NO_LEAGUE_TEAMS: i32 = 18;

fn expected_bonuses(records: &Records, team: &Team) -> i32 {
    let level = team.level();
    let teams = league_teams(records, team);
    let goal = usize::try_from(team.get::<i8>(BOARD_GOAL_AT)).unwrap_or(0).min(GOAL_ROWS.len() - 1);
    let rows: [i32; 5] = std::array::from_fn(|k| i32::from(club::<u16>(team, BONUS_ROWS_AT + 2 * k)));
    let row = match GOAL_ROWS[goal] {
        0 => (rows[0] + rows[1]) / 2,
        4 => (rows[3] + rows[4]) / 2,
        s => (rows[s - 1] + rows[s] + rows[s + 1]) / 3,
    };
    let (wins, per_club) = GOAL_WINS[goal];
    let won = wins + per_club * (teams - 10);
    let raise = i64::from(club::<u16>(team, 0x5c4) as i16) + 300;
    let mut v = (i64::from(won.wrapping_mul(14).wrapping_mul(row)) * raise / 300) as i32;
    let squad = i32::from(team.player_count() as i16);
    if level == 0 {
        if goal < 2 {
            v = v.wrapping_add(club::<i32>(team, TITLE_BONUS).wrapping_mul(squad));
        }
        if goal != 0 && goal < 4 {
            v = v.wrapping_add(squad.wrapping_mul(club::<i32>(team, EUROPE_BONUS)));
        }
    } else if team.get::<i8>(SHARED_AT) < 0 && goal < 4 {
        v = v.wrapping_add(squad.wrapping_mul(club::<i32>(team, PROMOTED_BONUS)));
    }
    v = v.wrapping_add(club::<i32>(team, LAST_BONUS).wrapping_mul(squad));
    if squad > 0 {
        let sum = team.players().into_iter().filter_map(|id| records.player(id)).fold(0i32, |s, p| s + i32::from(p.appearance_bonus()));
        v = v.wrapping_add(sum * (teams - 1) * 2 / squad * 14 * 100);
    }
    v
}

/// Whether the walk plans a club: below the tenth level, its +0x8b clear.
fn planned(team: &Team) -> bool {
    team.humans()[1] == 0 && team.level() < 10
}

/// The walk insures a planned club's players anew (`FUN_00767980` for
/// each of the squad): one below strength five not at all, else a fifth
/// of his salary when often hurt (the knocks' flag 8), three twentieths
/// now and then (4), a tenth else — in thousands at player +0x1f4.
const INSURED_FROM: u8 = 5;
const OFTEN_HURT: u16 = 8;
const NOW_AND_THEN: u16 = 4;

fn insure_squad(records: &mut Records, team: usize) {
    for id in records.teams[team].players() {
        let Some(p) = records.players.get_mut(usize::from(id)).filter(|_| id != 0) else { continue };
        let salary = u32::from(p.salary());
        let cover = if p.strength() < INSURED_FROM {
            0
        } else if p.knocks() & OFTEN_HURT != 0 {
            salary / 5
        } else if p.knocks() & NOW_AND_THEN != 0 {
            salary * 3 / 20
        } else {
            salary / 10
        };
        p.put::<i16>(EXTRA_INSURANCE, cover as i16);
    }
}

fn plan_season(team: &mut Team, second: bool, held: u8, cover: Cover) {
    let manager = team.humans()[0];
    let level = team.level();
    if !planned(team) {
        return;
    }
    let band = level.min(2);
    let flags = team.get::<u16>(FLAGS_AT);
    let cup = if flags & CUP_WINNER_FLAG != 0 { PLAN_CUP_WINNER } else { 0 };
    put::<i32>(team, 0x12c, PLAN_12C[usize::from(band)] + cup);
    let europe = if flags & CHAMPION_FLAG != 0 || held == 1 {
        PLAN_CHAMPION
    } else if flags & EUROPE_FLAG != 0 {
        PLAN_EUROPE
    } else {
        0
    };
    put::<i32>(team, 0x130, europe + if held == 1 || held == 2 { PLAN_HOLDER } else { 0 });
    let place = team.league_place();
    let steps = PLAN_STEP * (3 - i32::from(band));
    put::<i32>(team, 0x19c, steps);
    put::<i32>(team, 0x1a0, steps);
    let grade = match level {
        0 => 4u8.wrapping_sub(place / 10),
        1 => 3u8.wrapping_sub(place / 10),
        _ if place < 10 => 2,
        _ => 1,
    };
    put::<u16>(team, 0x5c4, PLAN_5C4);
    put::<u8>(team, 0x5e0, grade);
    if manager == 0 {
        put::<u8>(team, 0x5e2, u8::from(level == 0 && place < 10));
        put::<u8>(team, 0x5e1, 0);
    }
    // The first season's by the league (`DAT_00a3b350`, `DAT_00a3b364`,
    // `DAT_00a3b37c`) and twenty (`DAT_00a3b418`) for each of the expected
    // crowd, `FUN_00621143`'s 5 000 in that season.
    let stadium = if second {
        PLAN_1B0[usize::from(band)]
    } else {
        FIRST_PLAN_1B0[usize::from(band)] + NO_GATES_PLAN * FIRST_PLAN_1B0_PER
    };
    put::<i32>(team, 0x1b0, stadium);
    put::<i32>(team, 0x1b8, PLAN_1B8);
    put::<i32>(team, 0x17c, cover.wages);
    // The sponsors' signing closes with +0x1fc: twenty, or what +0x304
    // holds once set (`FUN_00716a87`'s tail).
    let set = club::<u16>(team, 0x304);
    put::<u16>(team, 0x1fc, if set == 0 { PLAN_1FC } else { set });
    // Before it the sponsor's rate at +0x504 by the level (20 000 in the
    // top three leagues, 10 000 below), which the plan's rest keeps within
    // 5 000 and 50 000 (`DAT_00a3b3ac`, `DAT_00a3b3bc`).
    put::<i32>(team, 0x504, if level < 3 { PLAN_RATE_TOP } else { PLAN_RATE_LOW });
    match level {
        0 => put::<u8>(team, 0x1f8, if team.get::<u8>(CLUB_CLASS) < HIGH_CLASS { 1 } else { 2 }),
        1 => put::<u8>(team, 0x1f8, 1),
        _ => {}
    }
    plan_rest(team, cover);
}

/// What the squad's insurance comes to: the players' own extra
/// insurance in thousands (player +0x1f4, the object's +0xbc;
/// `FUN_0061f9fc`) and the German clubs' compulsory one
/// ([`crate::finances::compulsory_insurance`], `FUN_0061fa79`); beside it
/// the squad's salaries in thousands (`FUN_0062023c`), which the walk
/// plans at +0x17c.
#[derive(Clone, Copy)]
struct Cover {
    extra: i32,
    compulsory: i32,
    wages: i32,
}
const EXTRA_INSURANCE: usize = 0x1f4;
const INSURANCE_UNIT: i32 = 1000;

fn insurance(records: &Records, team: &Team) -> Cover {
    let squad = || team.players().into_iter().filter_map(|id| records.player(id));
    let extra = squad().fold(0i32, |s, p| s.wrapping_add(i32::from(p.get::<i16>(EXTRA_INSURANCE)) * INSURANCE_UNIT));
    let wages = squad().fold(0i32, |s, p| s.wrapping_add(i32::from(p.salary()) * INSURANCE_UNIT));
    Cover { extra, compulsory: crate::finances::compulsory_insurance(records, team), wages }
}

/// The plan's rest copies into the season's block what stands planned
/// (`FUN_00673566`, which `FUN_0042b589` closes with): the grades' sum
/// at +0x1b4 and +0x2bc — `DAT_0089e450`'s row of +0x5e1 in ten
/// thousands and `DAT_0089e458`'s of +0x5e2 in hundred thousands —, the
/// four sums +0x164 to +0x170 at +0x26c to +0x278 and the four bytes
/// +0x1f8 to +0x1fb at +0x300 to +0x303; the insurance at +0x194 — the
/// players' own, or with +0x303 standing the sum at +0x5e4 (and that at
/// +0x29c as well, else nought there), the compulsory one beside —; the
/// running costs at +0x280: the four sums, 80 000 for each hand counted
/// at +0x300 (`DAT_00a3b380`) and +0x27c. (Its sponsors' sums, the drawn parts,
/// +0x27c's own figure (`FUN_00418ce7`) and the human's own are not
/// built.)
const GRADE_TENS: [i32; 4] = [0, 2, 20, 100];
const GRADE_HUNDREDS: [i32; 4] = [0, 2, 10, 30];

const HAND_COST: i32 = 80_000;

fn plan_rest(team: &mut Team, cover: Cover) {
    let row = |table: &[i32; 4], at: usize| table.get(usize::from(club::<u8>(team, at))).copied().unwrap_or(0);
    let grades = row(&GRADE_TENS, 0x5e1) * 10_000 + row(&GRADE_HUNDREDS, 0x5e2) * 100_000;
    put::<i32>(team, 0x1b4, grades);
    put::<i32>(team, 0x2bc, grades);
    for k in 0..4 {
        let v = club::<i32>(team, 0x164 + k * 4);
        put::<i32>(team, 0x26c + k * 4, v);
        let b = club::<u8>(team, 0x1f8 + k);
        put::<u8>(team, 0x300 + k, b);
    }
    let fixed = club::<i32>(team, 0x5e4);
    let (own, kept) = if club::<u8>(team, 0x303) == 0 { (cover.extra, 0) } else { (fixed, fixed) };
    put::<i32>(team, 0x194, own.wrapping_add(cover.compulsory));
    put::<i32>(team, 0x29c, kept);
    let running = (0..4).fold(0i32, |s, k| s.wrapping_add(club::<i32>(team, 0x164 + k * 4)));
    let hands = HAND_COST * i32::from(club::<u8>(team, 0x300));
    let v = running.wrapping_add(hands).wrapping_add(club::<i32>(team, 0x27c));
    put::<i32>(team, 0x280, v);
}

/// The plan's sums a season after the first sets up beside the clearing
/// (`FUN_00672839`), as far as they stand on the club alone: its money
/// band by league (+0x1f9: 2 the first, 1 the second, 0 lower; +0x1fa
/// nought) and what that band costs (+0x170, `DAT_00883558` thousands);
/// the first league's 200 000 at +0x12c and +0x134, 800 000 at +0x130
/// with flag 0x4000, a lower league's 100 000 at +0x12c with flag 0x8000,
/// 300 000 at +0x130 with 0x4000 and 50 000 at +0x134; +0x138 ten
/// thousands by the cup system's row and the league (`DAT_0089dd50`,
/// `DAT_008a0308`), +0x13c 600 000 more with flag 0x20, both standing in
/// the season's block as well (+0x240, +0x244); and two millions at
/// +0x5e8 and +0x5ec. (The staff's two salaries follow in `plan_staff`;
/// the other salaries, the stadium's and the youth's sums, its drawn
/// parts and the prices are not built.)
const BAND_COSTS: [i32; 3] = [12, 24, 72];
const PLAN_ROWS_START: [usize; 8] = [0, 6, 10, 12, 14, 16, 17, 18];
const PLAN_ROW: [i32; 23] = [800, 500, 90, 90, 90, 90, 600, 200, 50, 20, 400, 120, 1000, 120, 1000, 120, 200, 400, 100, 100, 100, 200, 500];
const FLAGS_AT: usize = 0x110;

fn plan_club(team: &mut Team, system: usize) {
    const UNIT: i32 = 1000;
    let level = team.level();
    let flags = team.get::<u16>(FLAGS_AT);
    let band: u8 = match level {
        0 => 2,
        1 => 1,
        _ => 0,
    };
    put::<u8>(team, 0x1f9, band);
    put::<u8>(team, 0x1fa, 0);
    put::<i32>(team, 0x170, BAND_COSTS[usize::from(band)] * UNIT);
    if level == 0 {
        put::<i32>(team, 0x134, 200 * UNIT);
        put::<i32>(team, 0x12c, 200 * UNIT);
        if flags & 0x4000 != 0 {
            put::<i32>(team, 0x130, 800 * UNIT);
        }
    } else {
        put::<i32>(team, 0x12c, if flags & 0x8000 != 0 { 100 * UNIT } else { 0 });
        if flags & 0x4000 != 0 {
            put::<i32>(team, 0x130, 300 * UNIT);
        }
        put::<i32>(team, 0x134, 50 * UNIT);
    }
    if level < 10 {
        let row = PLAN_ROWS_START.get(system).copied().unwrap_or(0) + usize::from(level);
        put::<i32>(team, 0x138, 10 * UNIT * PLAN_ROW.get(row).copied().unwrap_or(0));
    }
    if flags & 0x20 != 0 {
        let v = club::<i32>(team, 0x13c);
        put::<i32>(team, 0x13c, v + 600 * UNIT);
    }
    put::<i32>(team, 0x5e8, 2000 * UNIT);
    put::<i32>(team, 0x5ec, 2000 * UNIT);
    let (a, b) = (club::<i32>(team, 0x138), club::<i32>(team, 0x13c));
    put::<i32>(team, 0x240, a);
    put::<i32>(team, 0x244, b);
}

/// The season tickets a planned club means to sell, which the walk sets
/// at +0x124 (`FUN_0067324c` in `FUN_0042b589`, after the prices): its
/// league's row of `DAT_008a0248` (from `DAT_0089dd50` by the cup
/// system; 100 from the tenth level) times eight less the credit class
/// (+0xec); by the discount +0x490 four fifths and a hundredth for each
/// from twenty on, else two fifths and three hundredths each; a hundred
/// and the league's oddness less the squad's rank (+0x107) in
/// hundredths; 135 % for the title (flag 1), 120 % for the cup (2), 110 %
/// (0x10), 115 % for promotion (4), 110 % for 0x1000 or 0x4000; five
/// hundredths more for each of the board's verdict (+0x10e, signed); then
/// the four classes' shares — twice the club's class (+0x11e0) and 3, 30
/// and 10, the standing rest of a hundred — weighed by their prices
/// against the reference ones (`FUN_0078aa63`), their sum in tenths kept
/// within nought and fifteen, times it in tenths; at most what the
/// stadium lets (`FUN_00719204`: +0x492 hundredths of its places, or the
/// licence's spectators where bit 4 of +0x101 stands).
const SEASON_TICKETS: usize = 0x124;
/// The thousands a season perimeter advertising brings by the stadium's
/// level (`0x89e230`).
pub(crate) const PERIMETER_PER_LEVEL: [i16; 5] = [0, 10, 100, 180, 800];
const SEASON_TICKETS_BOOKED: usize = 0x22c;
const TICKET_BASES: [i32; 24] = [2000, 800, 150, 150, 150, 150, 2000, 800, 200, 100, 2000, 800, 4000, 800, 4000, 800, 3000, 2000, 1000, 1000, 1000, 4000, 2000, 0];
const NO_LEAGUE_TICKETS: i32 = 100;
const TICKET_DISCOUNT_AT: usize = 0x490;
const SQUAD_RANK_AT: usize = 0x130;
const TICKET_PRICES: [usize; 4] = [0x49c, 0x4a6, 0x4b0, 0x4ba];

fn ticket_target(records: &Records, team: &Team, system: usize, capacity: i32) -> i32 {
    let level = usize::from(team.level());
    let mut t = if level < 10 {
        let row = PLAN_ROWS_START.get(system).copied().unwrap_or(0) + level;
        TICKET_BASES.get(row).copied().unwrap_or(0).wrapping_mul(8 - i32::from(team.credit_class()))
    } else {
        NO_LEAGUE_TICKETS
    };
    let discount = i32::from(club::<i16>(team, TICKET_DISCOUNT_AT));
    t = if discount >= 20 { t.wrapping_mul(discount + 80) / 100 } else { t.wrapping_mul(discount * 3 + 40) / 100 };
    let n = league_teams(records, team);
    t = t.wrapping_mul(100 + n % 2 - i32::from(team.get::<u8>(SQUAD_RANK_AT))) / 100;
    let flags = team.get::<u16>(FLAGS_AT);
    for (bit, pct) in [(1u16, 135), (2, 120)] {
        if flags & bit != 0 {
            t = t.wrapping_mul(pct) / 100;
        }
    }
    if flags & 0x10 != 0 {
        t = t.wrapping_mul(11) / 10;
    }
    if flags & 4 != 0 {
        t = t.wrapping_mul(115) / 100;
    }
    if flags & 0x5000 != 0 {
        t = t.wrapping_mul(110) / 100;
    }
    t = t.wrapping_mul(i32::from(team.get::<i8>(VERDICT_AT)) * 5 + 100) / 100;
    let class = i32::from(team.get::<u8>(CLUB_CLASS));
    let price = |k: usize| club::<i16>(team, TICKET_PRICES[k]);
    let [box_ref, side_ref, behind_ref, stand_ref] = crate::tickets::REFERENCE_PRICES;
    let c = f64::from(class * 2);
    let boxes = (c + 3.0) as f32;
    let side = (c + 30.0) as f32;
    let behind = (c + 10.0) as f32;
    let standing = (100.0 - f64::from(boxes) - f64::from(behind) - f64::from(side)) as f32;
    let w = |v: f32, k: usize, r: i32| (f64::from(crate::tickets::weight(price(k), r)) * f64::from(v)) as f32;
    let (boxes, side, behind, standing) = (w(boxes, 3, box_ref), w(side, 2, side_ref), w(behind, 1, behind_ref), w(standing, 0, stand_ref));
    let mut f = ((((f64::from(boxes) + f64::from(side)) + f64::from(behind)) + f64::from(standing)) / 10.0) as f32;
    if f < 0.0 {
        f = 0.0;
    }
    if f > 15.0 {
        f = 15.0;
    }
    let t = crate::tickets::ftol(f64::from(t) * f64::from(f) / 10.0);
    let room = if crate::licence::conditions(team) & crate::licence::SPECTATORS != 0 {
        crate::licence::most_spectators(team)
    } else {
        i32::from(club::<i16>(team, FIFTY_AT)).wrapping_mul(capacity) / 100
    };
    t.min(room)
}

/// The clearing's own first-season plan (`FUN_00672839` while
/// `DAT_00b5cbc8` is one), in the place of the rows copied down and the
/// human's gates: the sales plan's five rows at the start's prices
/// (`DAT_00a3b424` thrice, `DAT_00a3b418`, `DAT_00a3b40c`, `DAT_00a3b3fc`
/// and `DAT_00a3b408`), +0x494 three and the discount at +0x490 twenty;
/// by the cup system's row (`DAT_0089dd50`) and the league, at most the
/// sixth, the season tickets at +0x124 the row of `DAT_008a0248` times
/// eight less the credit class (+0xec), and the season tickets' plan at
/// +0x120 the row's pair of `DAT_008a02a8` — the first and the second
/// times seven less the class — down to whole hundreds
/// (`FUN_0067575a`); +0x1fc twenty; the first league 2 000 000 at +0x18c,
/// 500 000 at +0x1a8 and 15 000 at +0x504 (`DAT_00a3b314`,
/// `DAT_00a3b348`, `DAT_00a3b3b0`), a lower one 50 000 at both and 5 000
/// (`DAT_00a3b38c`, `DAT_00a3b3cc`); the grades +0x5e0 to +0x5e2 to
/// nought; 100 000 at +0x1b8 (`DAT_00a3b37c`); +0x1f8 one in the second
/// league and in the first, two there for a club of class five or more
/// (team +0x875); a club sharing its stadium nought at +0x18c and
/// +0x1a8. (+0x1b0's league sums follow in [`clear_stadium`].) Measured
/// on the oracle's new game: all 108 clubs of the countries played.
const START_PRICES: [i16; 4] = [15, 20, 40, 150];
const START_494: u16 = 3;
const START_DISCOUNT: u16 = 20;
const START_PLAN_PAIRS: [(i32, i32); 24] = [
    (10000, 4000), (3000, 1500), (1000, 1000), (1000, 1000), (1000, 1000), (1000, 1000),
    (10000, 4000), (3000, 1500), (1000, 1000), (1000, 1000), (10000, 4000), (3000, 1500),
    (12000, 6000), (3000, 1500), (12000, 6000), (3000, 1500), (12000, 6000), (10000, 4000),
    (10000, 4000), (10000, 4000), (10000, 4000), (12000, 6000), (10000, 4000), (0, 0),
];
const START_ROWS: [usize; 12] = [0, 6, 10, 12, 14, 16, 17, 18, 19, 20, 21, 22];
const START_LEVELS: u8 = 5;
const START_PLAN_ROUND: i32 = 100;
const START_1FC: u16 = 20;

fn first_season_plan(team: &mut Team, system: usize) {
    for (&at, &price) in PLAN_ROWS.iter().zip(&START_PRICES) {
        for c in 0..5 {
            put::<i16>(team, at + c * 2, price);
        }
    }
    put::<u16>(team, 0x494, START_494);
    put::<u16>(team, TICKET_DISCOUNT_AT, START_DISCOUNT);
    let level = team.level();
    let row = START_ROWS.get(system).copied().unwrap_or(0) + usize::from(level.min(START_LEVELS));
    let class = i32::from(team.credit_class());
    let base = TICKET_BASES.get(row).copied().unwrap_or(0);
    put::<i32>(team, SEASON_TICKETS, base.wrapping_mul(8 - class));
    let (a, b) = START_PLAN_PAIRS.get(row).copied().unwrap_or((0, 0));
    put::<i32>(team, 0x120, (a + b * (7 - class)) / START_PLAN_ROUND * START_PLAN_ROUND);
    put::<u16>(team, 0x1fc, START_1FC);
    let (own, other, rate) = if level == 0 { (2_000_000, 500_000, 15_000) } else { (50_000, 50_000, 5_000) };
    put::<i32>(team, 0x18c, own);
    put::<i32>(team, 0x1a8, other);
    put::<i32>(team, SPONSOR_RATE, rate);
    for k in 0..3 {
        put::<u8>(team, 0x5e0 + k, 0);
    }
    put::<i32>(team, 0x1b8, PLAN_1B8);
    let band = match level {
        0 if team.get::<u8>(CLUB_CLASS) < HIGH_CLASS => 1,
        0 => 2,
        1 => 1,
        _ => 0,
    };
    put::<u8>(team, 0x1f8, band);
    // A club sharing its stadium has neither sum (the clearing's close,
    // `FUN_0063e793`).
    if team.get::<i8>(SHARED_AT) >= 0 {
        put::<i32>(team, 0x18c, 0);
        put::<i32>(team, 0x1a8, 0);
    }
}

/// The clearing of one club (`FUN_00672839`, reached through
/// `FUN_0042b589`): the season fields to nought, the sales plan's rows
/// all its first. Beside it `FUN_006720d8` stands the attendance plan
/// back up for a human club: the gates of its home games over their
/// count, which the season's end kept at the record's +0x340 and +0x92e
/// (`FUN_006b2eed`), rounded down to whole thousands (`FUN_00621143` over
/// `FUN_0069e34e`, `FUN_0067575a`; 5000 with no home game), or the money
/// trouble's cap byte of thousands when its flag stands. The board's clubs stand at nought there: the
/// original's club object carries no gates for them at that moment, so
/// its round lands on nought as well. Measured on the pair: Union's
/// 374 204 gates in 17 home games give 22 012, and 22 000 stand in the
/// new season, the divisor with them at 17.
/// In the game's first season, with the club's cup system in `first`,
/// the rows and the gates give way to [`first_season_plan`].
fn clear_club(team: &mut Team, first: Option<usize>) {
    for block in BOOKED_BLOCKS {
        for k in 0..BOOKED_LEN / 4 {
            put::<u32>(team, block + k * 4, 0);
        }
    }
    for k in 0..8 {
        put::<u32>(team, CLEARED_DWORDS + k * 4, 0);
    }
    put::<u32>(team, CLEARED_498, 0);
    put::<u16>(team, FIFTY_AT, 50);
    team.put::<u32>(TEAM_9EC, 0);
    if let Some(system) = first {
        first_season_plan(team, system);
        return;
    }
    for &at in &PLAN_ROWS {
        let row = club::<i16>(team, at);
        for c in 1..5 {
            put::<i16>(team, at + c * 2, row);
        }
    }
    if team.humans() == [0, 0] {
        return;
    }
    // The closed season's gates over its home games, as its end kept them
    // (`FUN_00621143`: club +0xd84 over `FUN_0069e34e`'s +0x92e; 5000 with
    // no home game).
    let home = i32::from(team.get::<u16>(DIVISOR_AT) as i16);
    let avg = if home < 1 { NO_GATES_PLAN } else { team.get::<i32>(crate::statistics::GATES_SUM) / home };
    let plan = if team.get::<u8>(CAP_FLAG) & CAPPED != 0 {
        i32::from(team.get::<u8>(CAP_AT)) * 1000
    } else {
        avg / 1000 * 1000
    };
    put::<i32>(team, 0x120, plan);
}

/// The new season's first day: the original's season-end block hands the
/// game to its new-season block (`FUN_006da3a9`'s tail, then `FUN_0065e659`
/// and `FUN_00675c1c` and `FUN_0042b2fc`). One season more and the start
/// year one further; the day, the week's start and the half weeks stand at
/// nought; the club's season in Europe opens again (measured on the pair:
/// the stage at 0, the round at -1). The July calendar is set for the new
/// year — the first day, the date, the day of the year and the year's
/// length, 366 when the new year is a leap year (`FUN_00675e65`). The
/// bank sets the year's rates and the funds' deposits settle at
/// their closing worth, the funds back at 1000 ([`crate::finances::new_rates`],
/// [`crate::finances::settle_funds`]). Then the leagues of the countries
/// played stand open again, every
/// player's season form starts from one week of 10, the kept countries'
/// contracts run on and their players develop ([`crate::rollover`]), the
/// season's lists clear with the fair-play and referees' tables seeded
/// afresh and the luck drawn anew ([`crate::statistics::open_lists`]),
/// and the season's bookings clear. Every club stands at its new league
/// ([`crate::promotion::place`]), the played countries' players open their
/// season ([`crate::rollover::open_played`]) and the national cups draw
/// their first rounds ([`crate::cup_draw`]) after the European cups open
/// ([`crate::europe_entry::open_season`]). Last a season after the first
/// draws its lottery below 1000, the first keeps 1. Beside it the original
/// fills the played countries' computer squads with youth and sets their
/// line-ups (the rest of `FUN_0077655c`) and refills the stars, the best
/// players and much money — unwritten here. (`FUN_0065eb48`, which walks every squad
/// player of the countries played, calls an empty `FUN_0065ebe4`: no
/// ageing happens there.)
pub fn open_season(records: &mut Records, random: &mut Random) -> Vec<SponsorEnded> {
    open_season_with(records, random, None)
}

/// The new season as [`open_season`] opens it, when the game's rules are
/// at hand: the kept countries' clubs taking new players where they are
/// thin ([`crate::newplayer::for_kept_club`] by the contract and value
/// tables), every club marking the men it counts on
/// ([`crate::squad_rank::mark_counted_on`]) and the boards setting every club's goals right after its
/// tactics ([`open_tactics`], `FUN_00772bee` in `FUN_0065e659`, which
/// comes before `FUN_0042b2fc`). In a new game's
/// first season the played clubs open by
/// [`crate::first_season::open_country`] instead, goals and all. The
/// season's grounds, which the game's turn draws behind the managers'
/// year ([`open_season_tail`]), it leaves out.
pub fn open_season_with(records: &mut Records, random: &mut Random, rules: Option<&crate::season::Rules>) -> Vec<SponsorEnded> {
    open_season_head(records, random, rules);
    open_managers(records, random);
    open_season_past_grounds(records, rules.map(|r| &r.discipline.mood), random)
}

/// The new season's block up to `FUN_0065e659`'s close, the lottery
/// (0x65eb36) its last draw: what [`open_season_with`] does before the
/// national coaches' turn (`FUN_006b9c81`), the qualifiers' and the
/// friendlies' draws (`FUN_0067c02f`, `FUN_006b9929`), which the game's
/// turn runs between it and [`open_season_tail`] (`FUN_006da3a9`).
pub fn open_season_head(records: &mut Records, random: &mut Random, rules: Option<&crate::season::Rules>) {
    let tables = rules.map(|r| (&r.contract, &r.value));
    roll_globals(&mut records.globals);
    // Every played club's youth counts its classes by the new year
    // (`FUN_00774088`'s walk, `FUN_00772bee`'s youth store).
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            crate::youth::recount(records, country as u8, number);
        }
    }
    // The season's first day lays the day table down (`FUN_00675c1c`'s
    // `FUN_00675eb3`) and copies today's pair of it to 0xb5cca0.
    crate::world_day::fill_day_table(records);
    let (year, of_year) = (records.globals.date()[2], records.globals.day_of_year());
    records.globals.put::<u16>(0xb5cca0, year);
    records.globals.put::<u16>(0xb5cca2, of_year);
    clear_objects(records);
    // The first season's contracts (`FUN_0065e429`, while 0xb5cbc8 is 1).
    if records.globals.seasons() == 1 && let Some(tables) = tables {
        crate::rollover::first_contracts(records, tables, random);
    }
    // The ranked leagues' clubs by their squads (`FUN_00778394`).
    crate::squad_rank::rank(records);
    crate::squad_rank::keep_scores(records);
    if let Some((_, values)) = tables {
        crate::squad_rank::mark_counted_on(records, values);
    }
    // The first season's played clubs open with their men's private lives,
    // presidents, goals and search plans (`FUN_00774088`).
    let first = records.globals.seasons() == 1;
    if first && let Some(rules) = rules {
        for country in crate::opponent::played_nations(records) {
            crate::first_season::open_country(records, rules, country, random);
        }
        // Then the clubs of the countries not played (`FUN_00774963`).
        crate::first_season::open_kept(records, rules, random);
    }
    crate::finances::new_rates(&mut records.globals, random);
    crate::finances::settle_funds(records);
    crate::opponent::open_leagues(records);
    clear_club_seasons(records);
    // Each played country's youth leagues start their season with the
    // senior ones (`FUN_00774088`'s last part).
    for country in crate::opponent::played_nations(records) {
        crate::youth_league::open_season(records, country);
    }
    crate::opponent::open_cups(records);
    crate::rollover::restart_form(records);
    crate::promotion::place(records);
    open_tactics(records, rules.filter(|_| !first), random);
    // Then, past the first season, the clubs of the countries not played
    // (`FUN_00774963`, right after `FUN_00774088`'s last country).
    if !first && let Some(rules) = rules {
        open_kept(records, rules, random);
    }
    crate::statistics::open_fielded(records);
    crate::rollover::open_played(records, tables, random);
    // The played countries' top scorers and trainers take their odds
    // (`FUN_0077655c`'s `FUN_007776c9`, `FUN_007771ae`).
    crate::season_odds::open_lists(records, random);
    crate::rollover::open_kept(records, tables, random);
    // The computer clubs fill the posts still empty, twice behind the
    // co-trainers' markets made anew (`FUN_00409130`, `FUN_00409a3f`,
    // `FUN_006c26e5`).
    crate::staff_hires::open_season(records, random);
    // The tournaments' nations take their odds, the European
    // championship's then the world cup's (`FUN_0077713a` at 0x65e811,
    // before the luck loop).
    if let Some(rules) = rules {
        crate::season_odds::nation_odds(records, &rules.pitch.european, random);
    }
    crate::statistics::open_lists(records, random);
    // Every season, past the luck loop and its four calls that draw
    // nothing (`FUN_0077d3d1`, `FUN_006db5fc`, `FUN_006dba70`,
    // `FUN_006db582`), the merchandises' weeks of delivery
    // (`FUN_00613f70` at 0x65ea26, before the `DAT_00b5cbc8` gate);
    // `FUN_00614477`, `FUN_006753f4` and `FUN_006815cf` draw nothing.
    if let Some(rules) = rules {
        crate::merchandise::open_weeks(records, &rules.merchandise, random);
    }
    // Then `FUN_0065e659`'s close: past the first season the national
    // teams' year (`FUN_006bbee3`, even start years) and the stars' refill
    // (`FUN_0077841a`, [`crate::stars::pick`], drawing nothing), the
    // lottery (0x65eb36), all before the managers' year (`FUN_00775219`).
    draw_lottery(&mut records.globals, random);
}

/// The new season's block from the managers' year (`FUN_00775219` at
/// 0x6da57f, behind `FUN_006b9929`) on, as the game's turn runs it: right
/// behind the managers' year the season's grounds are drawn
/// (`FUN_0078fc80` at 0x6da584, [`crate::year::draw_grounds`]), and only
/// then do the European cups open and the cups draw.
pub fn open_season_tail(records: &mut Records, mood: Option<&MoodTables>, random: &mut Random) -> Vec<SponsorEnded> {
    open_managers(records, random);
    crate::year::draw_grounds(records, random);
    open_season_past_grounds(records, mood, random)
}

/// The new season's block past the managers' year and the season's
/// grounds: the European cups open (`FUN_0041bb6c`) and the national cups
/// draw (`FUN_006cc3ff`), and the rest.
pub fn open_season_past_grounds(records: &mut Records, mood: Option<&MoodTables>, random: &mut Random) -> Vec<SponsorEnded> {
    let first = records.globals.seasons() == 1;
    crate::europe_entry::open_season(records, random);
    crate::cup_draw::draw(records, random);
    // The staff markets and the pre-season's Turniere (`FUN_007719a6`),
    // before the clubs' walk.
    crate::staff_market::open_season(records, random);
    crate::tournament::open_preseason(records, random);
    // The first season's half of `FUN_0065e659` (`DAT_00b5cbc8` at one):
    // the five lawyers'
    // ranks with two swapped by a draw, the counters and player lists
    // cleared, the national teams rebuilt (`FUN_006b93f2`) and the market
    // opened (`FUN_00405f2f`); `FUN_006bc35f` and `FUN_00408fbd` between
    // them draw nothing.
    if first {
        crate::court::open_ranks(records, random);
        // Sixty bytes at 0xb5df6c to nought, the season's player lists
        // (`0xb0b6b8`) to 0xff, the word at 0xb5dfc0 to 0xffff, the least
        // strength to one; 0xb5dfac would take 0xa3b35c, which the replica
        // keeps where the save has it. The table at 0x89fe44, walked into
        // 0xb5df6c and 0xb0b6b8, stands empty at a new game.
        for at in (0xb5df6c..0xb5df6c + 0x3c).step_by(2) {
            records.globals.put::<u16>(at, 0);
        }
        if let Some(rows) = records.block_mut(crate::statistics::LISTS)
            && let Some(head) = rows.get_mut(..0x3c)
        {
            head.fill(0xff);
        }
        records.globals.put::<u16>(0xb5dfc0, 0xffff);
        records.globals.set_least_strength(1);
        crate::season_odds::open_national_teams(records, random);
        crate::stock::open(records, random);
    }
    clear_human_season(records);
    let told = walk_clubs(records, mood, random);
    keep_club_money(records);
    walk_played_clubs(records);
    told
}

/// The objects the new season clears whole (`FUN_0065e659`'s
/// `FUN_007cff4b` calls): the betting office's season offer
/// (`0x1c65e88`, filled again by [`crate::season_odds`]), three without a
/// reader in the replica, the eleven of the year (`0xa2e0d8`), the
/// extension talks (`0x1c53ee8`), the negotiation appointments
/// (`0x1c54000`) and `0x8eabe8`. The tables of the countries kept in
/// short start afresh, each its country's number only (`FUN_006815cf`).
const CLEARED_OBJECTS: [&str; 8] =
    ["0x1c65e88", "0x1c51940", "0x1c4be78", "0x1baa1e0", "0x8eabe8", "0xa2e0d8", "0x1c54000", "0x1c53ee8"];
const KEPT_TABLES: &str = "0xb9f8f8";
const KEPT_TABLE: usize = 0xc;
const KEPT_COUNTRIES: usize = 0x75;

fn clear_objects(records: &mut Records) {
    for name in CLEARED_OBJECTS {
        if let Some(b) = records.block_mut(name) {
            b.fill(0);
        }
    }
    if let Some(b) = records.block_mut(KEPT_TABLES) {
        b.fill(0);
        for country in 1..KEPT_COUNTRIES {
            if let Some(w) = b.get_mut(country * KEPT_TABLE..country * KEPT_TABLE + 2) {
                w.copy_from_slice(&(country as i16).to_le_bytes());
            }
        }
    }
}

/// A manager's record: a standing of his own (the manager object's +0x30),
/// his marks' sum and count (+0x34, +0x36), the game's mode (+0x40).
const OWN_STANDING: usize = 0x11c;
const MARKS_SUM: usize = 0x120;
const MARKS_COUNT: usize = 0x122;
const MODE_WITH_STANDING: i16 = 9;
const STANDING_MOST: i16 = 70;

/// The played clubs' staff at the season's end (`FUN_00624e4f`'s
/// `FUN_006247a0`, `FUN_00624806` for each club): its manager-trainer,
/// trainer and manager (team +0x9c, +0x9e, +0xa0), each with two
/// contract years or more, a year less (the person's +0x2c), a season
/// more at the club (+0x34) and his +0x36 halved — the staff's season
/// end behind it ([`crate::staff_aging`]) clears it in the played bands,
/// his +0x2d too. One with
/// less the club lets go by a draw of a hundred under 0, 30, 50 or 90
/// as it fell short of its goal by no place, one, two, three and more
/// (team +0x137, `DAT_00891240`), or at once while his +0x4e is set: his
/// years nought, his post empty — the manager-trainer's taking the other
/// two along — for the new season's staff market (`FUN_00409a3f`). Kept,
/// the original draws him one to three more years that it never saves.
const STAFF_YEARS: usize = 0x2c;
const STAFF_SEASONS: usize = 0x34;
const STAFF_HALVED: usize = 0x36;
const STAFF_GOING: usize = 0x4e;
const LAST_PERSON: u16 = 0x5db;
const STAFF_VERDICT: usize = 0x137;
const LET_GO: [u32; 4] = [0, 30, 50, 90];
const LET_GO_DIE: u32 = 100;
const KEPT_DIE: u32 = 3;

fn close_staff(records: &mut Records, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let Some(team) = records.team(country, number) else { continue };
            let short = usize::try_from(-i32::from(team.get::<i8>(STAFF_VERDICT))).unwrap_or(0).min(3);
            for post in 0..3 {
                let Some(team) = records.team(country, number) else { break };
                let id = team.staff()[post];
                if id == 0 || id > LAST_PERSON {
                    continue;
                }
                let Some(p) = records.persons.get_mut(usize::from(id)) else { continue };
                let years = p.get::<u8>(STAFF_YEARS);
                if years >= 2 {
                    p.put::<u8>(STAFF_YEARS, years - 1);
                    p.put::<u8>(STAFF_SEASONS, p.get::<u8>(STAFF_SEASONS).wrapping_add(1));
                    p.put::<i16>(STAFF_HALVED, p.get::<i16>(STAFF_HALVED) / 2);
                } else if p.get::<u8>(STAFF_GOING) == 0 && random.below(LET_GO_DIE) >= LET_GO[short] {
                    random.below(KEPT_DIE);
                    continue;
                } else {
                    p.put::<u8>(STAFF_YEARS, 0);
                    if let Some(team) = records.team_mut(country, number) {
                        let mut staff = team.staff();
                        match post {
                            0 => staff = [0; 3],
                            _ => staff[post] = 0,
                        }
                        team.set_staff(staff);
                    }
                }
                crate::staff_market::store_person(records, id);
            }
        }
    }
}

/// The season's end for the human managers (`FUN_00624e4f`'s
/// `FUN_006fd282` for each): a year more as a trainer; in the game's mode
/// 9, his standing by his marks' average over the season — down three
/// below 60, two below 70, one below 80, one even chance in two below 85,
/// up one even chance in two from 98 while it stands below 70; the
/// played clubs' staff first ([`close_staff`]). (The rest of
/// `FUN_00624e4f` — the comparison's marks — is not built.)
pub fn close_managers(records: &mut Records, random: &mut Random) {
    close_staff(records, random);
    for n in 0..usize::from(records.globals.humans()) {
        let Some(m) = records.managers.get_mut(n) else { continue };
        m.set_trainer_years(m.trainer_years().wrapping_add(1));
        let count = m.get::<i16>(MARKS_COUNT);
        if m.mode() != MODE_WITH_STANDING || count == 0 {
            continue;
        }
        let average = i32::from(m.get::<i16>(MARKS_SUM)) * 100 / i32::from(count);
        let standing = m.get::<i16>(OWN_STANDING);
        let by = if average < 9801 {
            match average {
                ..6000 => -3,
                6000..7000 => -2,
                7000..8000 => -1,
                8000..8500 if random.below(2) != 0 => -1,
                _ => 0,
            }
        } else if standing < STANDING_MOST && random.below(2) != 0 {
            1
        } else {
            0
        };
        m.put::<i16>(OWN_STANDING, standing.wrapping_add(by));
    }
}

/// A manager's nerves (the object's +0x32), the board's confidence and
/// its bonus (+0x9c, +0xa1), two counts the career caps (+0x9e at 18,
/// +0x9f at 9), the season's flags and fields the new season clears, his
/// club's cash as it opens (+0x114), and fifty entries of 0x3a from +0x86c
/// (the object's +0x720) with a flag, a word and a count kept below 100.
const NERVES: usize = 0x11e;
const NERVES_LOW: i16 = 20;
const NERVES_LIFT: i16 = 80;
const CONFIDENCE_BONUS: usize = 0x189;
const CAREER_CAPS: [(usize, u8); 2] = [(0x186, 18), (0x187, 9)];
const CLUB_CASH: usize = 0x2ec;
const ENTRIES_AT: usize = 0x86c;
const ENTRY: usize = 0x3a;
const ENTRIES: usize = 50;

/// The new season opens the human managers' year (`FUN_00775219`): his
/// club's cash noted, the board's confidence moved by its bonus within 0
/// and 100 and then lifted by ten below 70 or five below 90, the career's
/// two counts capped, his nerves eighty up when at 20 or below and else
/// back at a hundred less a draw below five, and the season's marks,
/// flags and his entries' flags cleared; then the humans' statistics of
/// their last match cleared. (The career's counts by the
/// titles of the last seasons, the training plan's reset and the rest of
/// `FUN_00775219` are not built.)
pub fn open_managers(records: &mut Records, random: &mut Random) {
    for n in 0..usize::from(records.globals.humans()) {
        let Some(m) = records.managers.get(n) else { continue };
        let (country, number) = (m.country(), m.team());
        let cash = Some(number)
            .filter(|_| number > 0 || country > 0)
            .and_then(|t| records.team(country, t))
            .map(|t| club::<i64>(t, CASH));
        let Some(m) = records.managers.get_mut(n) else { continue };
        if let Some(cash) = cash {
            m.put::<i32>(CLUB_CASH, cash.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32);
        }
        let bonus = i16::from(m.get::<i8>(CONFIDENCE_BONUS));
        let mut confidence = (m.confidence().wrapping_add(bonus)).clamp(0, 100);
        if confidence < 70 {
            confidence += 10;
        } else if confidence < 90 {
            confidence += 5;
        }
        m.set_confidence(confidence);
        for (at, most) in CAREER_CAPS {
            if m.get::<u8>(at) > most {
                m.put::<u8>(at, most);
            }
        }
        let nerves = m.get::<i16>(NERVES);
        let nerves = if nerves <= NERVES_LOW { nerves + NERVES_LIFT } else { 100 - random.below(5) as i16 };
        m.put::<i16>(NERVES, nerves);
        m.put::<u8>(0x1f18, 0);
        m.put::<u32>(0x1f1c, m.get::<u32>(0x1f1c) & 0xffff_f1ca);
        m.put::<u16>(0x1f0, 0);
        m.put::<i16>(MARKS_COUNT, 0);
        m.put::<i16>(MARKS_SUM, 0);
        m.put::<u8>(0x19a, 0);
        m.put::<u32>(0x1a8, 0);
        for k in 0..ENTRIES {
            let at = ENTRIES_AT + k * ENTRY;
            m.put::<u8>(at, 0);
            m.put::<u16>(at + 6, 0);
            if m.get::<i16>(at + 4) > 99 {
                m.put::<i16>(at + 4, 0);
            }
        }
    }
    // Last, the four humans' statistics of their last match go
    // (`FUN_007cff4b` on `0x1c26dd8` + slot × 0x2058).
    for slot in 0..LAST_MATCH_SLOTS {
        if let Some(b) = records.block_mut(&format!("{LAST_MATCH}[{slot}]")) {
            b.fill(0);
        }
    }
}

/// The humans' statistics of their last match, by slot.
const LAST_MATCH: &str = "0x1c26dd8";
const LAST_MATCH_SLOTS: usize = 4;

/// The human manager's copy of his club's money, as the new season opens
/// it (`FUN_00775219`'s `FUN_0078605e`: the club object's thousand bytes
/// from +0x210 into the manager's +0x1370, record +0x14c0) and as every
/// week ends, before the advance sales (`FUN_0064e40f`).
const MANAGER_MONEY: usize = 0x14c0;
const MONEY_LEN: usize = 1000;

pub(crate) fn keep_club_money(records: &mut Records) {
    for n in 0..usize::from(records.globals.humans()) {
        let Some(m) = records.managers.get(n) else { continue };
        let (country, number) = (m.country(), m.team());
        if country == 0 {
            continue;
        }
        let Some(team) = records.team(country, number) else { continue };
        let money: Vec<u8> = (0..MONEY_LEN).map(|k| club::<u8>(team, CASH + k)).collect();
        let Some(m) = records.managers.get_mut(n) else { continue };
        for (k, b) in money.into_iter().enumerate() {
            m.put::<u8>(MANAGER_MONEY + k, b);
        }
    }
}

/// The youth support a club's youth is classed by (club +0x1a8, team
/// +0x420): above 600 000 rich (`DAT_00a3b340`), below 300 000 poor
/// (`DAT_00a3b35c`), between them middling.
const YOUTH_SUPPORT: usize = 0x1a8;
const YOUTH_RICH: i32 = 600_000;
const YOUTH_POOR: i32 = 300_000;
/// A loan's flags and its end (years × 1000 + the day), in each of the
/// eight loans from club +0x318, 0x18 apart; the bit of one in use.
const LOANS_AT: usize = 0x318;
const LOAN_SLOTS: usize = 8;
const LOAN_STRIDE: usize = 0x18;
const LOAN_FLAGS: usize = 0xf;
const LOAN_END: usize = 0x14;
const LOAN_IN_USE: u8 = 1;
const LOAN_YEAR: i16 = 1000;
/// What a club pays its reserve team (club +0x18c) and the reserve's other
/// income it goes into (club +0x2c4); the reserve's number in the team
/// record's second link (+0x873, `FUN_0063e7cf`).
const OWN_STADIUM_MONEY: usize = 0x18c;
const OTHER_INCOME: usize = 0x2c4;

/// The played countries' clubs once more, behind the clubs' walk and the
/// managers' copy of their money (`FUN_00775066`, `FUN_00774a99` per
/// country, the main one first): every loan in use comes a year nearer
/// its end, the club's youth is classed by its support
/// ([`crate::youth_league::class_youth`]), and a club with a reserve team
/// puts its +0x18c into the reserve's other income — which the clearing
/// has just put to nought. The rating the walk reckons at the club
/// object's +0x111 — ten, the cash in millions once it lies beyond half a
/// million either way, the league's and the list place's points, five for
/// the title or two for (`FUN_0069a2e5`) — never reaches the team record
/// (`FUN_0063c908` stores no +0x111) and is not kept.
pub(crate) fn walk_played_clubs(records: &mut Records) {
    for country in crate::opponent::played_nations(records) {
        let clubs = records.countries.team_count(usize::from(country)).max(0) as u16;
        for number in 0..clubs {
            let Some(team) = records.team_mut(country, number) else { continue };
            for k in 0..LOAN_SLOTS {
                let at = LOANS_AT + k * LOAN_STRIDE;
                if club::<u8>(team, at + LOAN_FLAGS) & LOAN_IN_USE != 0 {
                    let end = club::<i16>(team, at + LOAN_END);
                    put::<i16>(team, at + LOAN_END, end.wrapping_sub(LOAN_YEAR));
                }
            }
            let support = club::<i32>(team, YOUTH_SUPPORT);
            let class = if support > YOUTH_RICH {
                1
            } else if support < YOUTH_POOR {
                3
            } else {
                2
            };
            let (reserve, money) = (team.linked()[1], club::<i32>(team, OWN_STADIUM_MONEY));
            crate::youth_league::class_youth(records, country, usize::from(number), class);
            // A link past the country's clubs names one of its amateur
            // clubs (`FUN_0063dd1c` beyond the count), whose record keeps
            // no income.
            if reserve >= 0 && (reserve as u16) < clubs {
                if let Some(r) = records.team_mut(country, reserve as u16) {
                    let income = club::<i32>(r, OTHER_INCOME);
                    put::<i32>(r, OTHER_INCOME, income.wrapping_add(money));
                }
            }
        }
    }
}

/// What the new season puts to nought of a human club's extra data, as
/// the original's first day after the turn stands: last week's and the
/// season's training units. (Its training plan stands at nought there
/// too, filled again before it trains; the replica keeps the plan.)
const HUMAN_SEASON_COUNTERS: [(usize, usize); 2] = [(0x315, 39), (0x33c, 78)];

/// What every club's new season clears (`FUN_00772bee`'s `FUN_0063f5d3`,
/// with `FUN_00775219`'s fitness count of a human club):
/// team +0x312 to 0xff, the 0x18 bytes from +0x2ca; of a human club's
/// extra data the away gates, the opposing fans' gates and the home
/// incomes by game, the goals by the minute both ways (two hundred bytes
/// each), and two tables of 0x2e. (Two more it clears at +0x8b8 and
/// +0x8e6 the open club object holds as +0xd8e and +0xdbc, and writes back
/// as they were when the club closes.)
const CLUB_SEASON_MARK: usize = 0x312;
const CLUB_SEASON_CLEARED: (usize, usize) = (0x2ca, 0x18);
const HUMAN_SEASON_CLEARED: [(usize, usize); 7] = [
    (0x398, 0x5c),
    (0x3f4, 0x5c),
    (0x450, 0x5c),
    (0x914, 200),
    (0x9dc, 200),
    (0xaa4, 0x2e),
    (0xad2, 0x2e),
];

/// The club's own season fields `FUN_00772bee` puts to nought, as the
/// team record holds them (club object ← record): +0xd24/+0xd25 (+0x260,
/// +0x261), the 0x5c bytes of +0xd28 (+0x264), +0xd8c (+0x2c8), +0x112
/// (+0x13b), +0xb4 to +0xb6 (+0xd4), +0xca/+0xcb (+0xea), +0xd8 (+0xfc,
/// a word), +0xda to +0xdd (+0xf8), +0xde (+0x10c), +0xf7 (+0x125), +0x8c
/// and +0x8e (+0xae, +0xb0, words), +0xdf1 (+0x303), +0xdea/+0xdeb
/// (+0x332) and the words +0xdec/+0xdee (+0x334, +0x336).
const CLUB_SEASON_ZEROS: [(usize, usize); 15] = [
    (0x260, 2),
    (0x264, 0x5c),
    (0x2c8, 2),
    (0x13b, 1),
    (0xd4, 3),
    (0xea, 2),
    (0xfc, 2),
    (0xf8, 4),
    (0x10c, 1),
    (0x125, 1),
    (0xae, 2),
    (0xb0, 2),
    (0x303, 1),
    (0x332, 2),
    (0x334, 4),
];
/// Its flag word +0xdf8 (+0x308) keeps only these bits, its +0x100
/// (+0x12a) the two above its lowest, its +0x102 (+0x12c) its half's
/// 0xaf.
const CLUB_SEASON_FLAGS: (usize, u32) =
    (0x308, 0xffffdfeb & 0xfffff4ff & 0xffffbf1f & 0xfffc7fff & 0xffe3ffff & 0xffdfffff);
/// From the second season on its +0x124 keeps its half's top nibble
/// (`FUN_0069d528`).
const SECOND_SEASON_BYTE: usize = 0x124;

const CLUB_SEASON_SHIFTS: [(usize, u8, u8); 2] = [(0x12a, 2, 3), (0x12c, 1, 0xaf)];
/// What its `FUN_00699524` clears on the team record itself: +0x8e8,
/// +0x8e9, +0x8ec, +0x8ed, the four bytes of +0x37c, the eight of +0x380,
/// the ten of +0x388 (the players to keep, FUN_0069d7f5), the sixteen of
/// +0x930, the eight of +0x940, and +0x338 to +0x33c; +0x8ea and +0x8eb
/// it halves.
const TEAM_SEASON_ZEROS: [(usize, usize); 8] = [
    (0x8e8, 2),
    (0x8ec, 2),
    (0x37c, 4),
    (0x380, 8),
    (0x388, 10),
    (0x930, 0x10),
    (0x940, 8),
    (0x338, 5),
];
const TEAM_SEASON_HALVED: [usize; 2] = [0x8ea, 0x8eb];
/// A human club's +0xb0 and +0xff live in its extra data (+0x394, the
/// special bonus, and +0x8a4).
const HUMAN_CLUB_ZEROS: [(usize, usize); 2] = [(0x394, 4), (0x8a4, 1)];

/// Each played club's class for the new season (`FUN_00772bee`, club
/// +0x113, team +0x13c), by its league and its place in the new list: a
/// club of the main country 6, 5 or 4 in the first league (the first six
/// places, the next six, the rest), 3 or 2 in the second (the first
/// six), England's third league 1 and lower 0, any other main country's
/// lower leagues 1 for the first six places and 0; a club of a more
/// country 9, 8 or 7 by its place; one in no league 0, its place too and
/// +0x134 at five.
pub(crate) const CLASS_AT: usize = 0x13c;
const NO_LEAGUE_FORECAST: usize = 0x134;

#[cfg(test)]
pub(crate) fn set_classes(records: &mut Records) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            set_class(records, country, number);
        }
    }
}

/// One club's class as [`set_classes`] sets it, after its goals in
/// `FUN_00772bee`.
fn set_class(records: &mut Records, country: u16, number: u16) {
    let main = records.globals.main_country();
    let Some(team) = records.team_mut(country, number) else { return };
    let (level, place) = (team.level(), team.league_place());
    let by_place = |first: u8, second: u8, rest: u8| if place < 6 { first } else if place < 12 { second } else { rest };
    let class = if country as i16 == main {
        match level {
            0 => by_place(6, 5, 4),
            1 => by_place(3, 2, 2),
            _ if country == 16 => u8::from(level == 2),
            _ => by_place(1, 0, 0),
        }
    } else {
        by_place(9, 8, 7)
    };
    team.put::<u8>(CLASS_AT, class);
    if level == 10 {
        team.put::<u8>(NO_LEAGUE_FORECAST, 5);
        team.set_league_place(0);
        team.put::<u8>(CLASS_AT, 0);
    }
}

/// What each played club's standing opens the new season at, beside its
/// class (`FUN_00772bee`, its tactics set before by [`open_tactics`]): the respect it is held in (club +0x92, team
/// +0xb6) five for each club below it in its league and thirty — a club in
/// no league counted as of 24 —, ten more by a byte at +0x134 of 16 and
/// up, ten less below 5; the mood (club +0x9e, team +0xc4) 80 and a draw
/// below 41; then by the season just played: the champion 30 more of both,
/// the runner-up 20, a UEFA cup entrant 10, the promoted 20 more mood but
/// 30 less respect and their will ten up (team +0x95a, within ±200), the
/// relegated 30 less mood, 10 more respect, the will ten down — the first
/// of these that holds —, and the cup winner 20 more mood and 10 more
/// respect besides. Last a draw below 100 at club +0xdf0 (team +0x302).
/// The club's tactics (`FUN_00698598` … `FUN_00698bde`): five fields of
/// three bits in club +0xa2 (team +0xc8) and the bytes +0x9f and +0xa5
/// (team +0xc5, +0xcb), each 0 to 5; the new season sets them all to 5
/// less a fifth of the club's place, one more two times in three.
const TACTICS_TOP: i32 = 5;
const TACTICS_PLACES: i32 = 5;
const TACTICS_AT: usize = 0xc8;
const TACTIC_FIELDS: u16 = 5;
const TACTIC_BITS: u16 = 0x7fff;
const TACTIC_BYTES: [usize; 2] = [0xc5, 0xcb];
const RESPECT_FLOOR: i32 = 30;
/// The respect stays within nought and 200, as every change of it keeps
/// it (`FUN_00714849`).
const RESPECT_MOST: i32 = 200;
const RESPECT_STEP: i32 = 5;
const NO_LEAGUE_CLUBS: i32 = 24;
const MOOD_BASE: u8 = 80;
const MOOD_DRAW: u32 = 41;
const SEASON_FLAGS: usize = 0x110;
/// The season's marks in turn: the flag, the mood's and the respect's
/// change, the will's.
const SEASON_STANDINGS: [(u16, i8, i16, i16); 5] =
    [(1, 30, 30, 0), (2, 20, 20, 0), (0x10, 10, 10, 0), (4, 20, -30, 10), (8, -30, 10, -10)];
const CUP_WON: u16 = 0x1000;
const WILL_SHIFT: usize = 0x95a;
const WILL_MOST: i16 = 200;
const SEASON_DRAW: usize = 0x302;
/// The club's worth as the season starts (club +0x218).
const SEASON_START_WORTH: usize = 0x218;
/// Two bytes of past seasons (club +0xee, +0xef), and the season's
/// honours the second takes a bit for: the title, second place, the UEFA
/// cup, the cup.
const PAST_SEASONS: [usize; 2] = [0x11e, 0x11f];
const HONOURS: u16 = 1 | 2 | 0x10 | 0x1000;
/// The club's situation for the season (club +0xed, team +0x11d): 2 after
/// three marks in the past seasons' byte, 3 after five seasons of
/// honours, 6 or 7 when its last season fell more than three places short
/// of its goal or went more than three past it (team +0x137), else 1
/// where its stadium's byte +0x67 (its block's data) stands at nought,
/// and 0.
const SITUATION_AT: usize = 0x11d;
const VERDICT_AT: usize = 0x137;
const STADIUMS: &str = "0x1a48138";
const STADIUM_OWN: usize = 0x67;

/// The tactics every played club opens the season with — past the first
/// season a computer club's cash brought within bounds first
/// ([`trim_cash`]) —, set before its class — a club gone down to no league still by the place it last held.
/// Past the first season, with the rules at hand, each club's board sets
/// its goals right after ([`crate::season::open_club_goals`]); then the
/// club takes its class ([`set_class`]) and its standing
/// ([`open_standing`]: respect, mood, the draw in 100), and past the
/// first season its shirt numbers, a computer club's, and its search plan
/// ([`crate::search_plan::plan_season`]), as `FUN_00772bee` does club by
/// club in `FUN_00774088`'s order: the leagues by level and list, then
/// the clubs in none.
pub(crate) fn open_tactics(records: &mut Records, rules: Option<&crate::season::Rules>, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        for (number, _, _) in crate::first_season::opening_order(records, country) {
            open_club_season(records, rules, (country, number), false, random);
        }
    }
}

/// Past the first season the countries not played (1 to 0x74,
/// `FUN_00676c03` false) open their clubs' season right after the played
/// ones' (`FUN_00774963`, called at 0x65e78f): each club at the first
/// level (club +0x105 nought) by `FUN_00772bee(club, 0, 0)` — its cash set
/// to five million (`DAT_00a3b2e8`, no trim), its tactics, goals one and
/// one with no draw, its class, its standing as of a league of 24, its
/// shirts and search plan —, then its ticket prices' five rows at the
/// start's.
pub(crate) fn open_kept(records: &mut Records, rules: &crate::season::Rules, random: &mut Random) {
    for country in 1..crate::first_season::KEPT_COUNTRIES {
        if records.globals.played(country as i16) {
            continue;
        }
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let Some(team) = records.team_mut(country, number) else { continue };
            team.set_level(0);
            open_club_season(records, Some(rules), (country, number), true, random);
            if let Some(team) = records.team_mut(country, number) {
                crate::first_season::kept_prices(team);
            }
        }
    }
}

/// One club's season opened past its first (`FUN_00772bee`); `kept` for a
/// club of a country not played, which `FUN_00774963` opens with no
/// league (`param_2`, `param_3` nought).
fn open_club_season(
    records: &mut Records,
    rules: Option<&crate::season::Rules>,
    (country, number): (u16, u16),
    kept: bool,
    random: &mut Random,
) {
    {
            let Some(team) = records.team_mut(country, number) else { return };
            if kept {
                put::<i64>(team, CASH, CASH_WELL);
            } else if rules.is_some() && team.humans() == [0, 0] {
                trim_cash(team, random);
            }
            let mut setting = TACTICS_TOP - i32::from(team.league_place()) / TACTICS_PLACES;
            if random.below(3) != 0 {
                setting += 1;
            }
            let setting = setting.clamp(0, TACTICS_TOP) as u16;
            let fields = (0..TACTIC_FIELDS).fold(0u16, |v, k| v | setting << (3 * k));
            team.put::<u16>(TACTICS_AT, team.get::<u16>(TACTICS_AT) & !TACTIC_BITS | fields);
            for at in TACTIC_BYTES {
                team.put::<u8>(at, setting as u8);
            }
            if kept {
                // No league: goals one and one (club +0x10c, +0x10d).
                team.put::<u8>(KEPT_GOALS[0], 1);
                team.put::<u8>(KEPT_GOALS[1], 1);
            } else if let Some(rules) = rules {
                crate::season::open_club_goals(records, rules, (country, number), random);
            }
            set_class(records, country, number);
            open_standing(records, country, number, !kept, random);
            if rules.is_some() {
                // A club no human manages gets its shirt numbers again
                // (0x773a55, `FUN_006d924a(club, 0, 0)`), then the
                // season's search plan (0x773c42, `FUN_006a01b8` and
                // `FUN_006a03fb(club, 0)`).
                if records.team(country, number).is_some_and(|t| t.humans()[0] == 0)
                    && let Some(index) = records.team_index(country, number)
                {
                    renumber_shirts(records, index, false, random);
                }
                crate::search_plan::plan_season(records, random, (country as u8, number as i16));
            }
    }
}

/// The goals of a club opened with no league (team +0x135, +0x136).
const KEPT_GOALS: [usize; 2] = [0x135, 0x136];

/// What a computer club's cash is brought to as its season opens
/// (`FUN_00772bee`'s start, club +0x210, for a club of a played country
/// with neither human at +0x8a/+0x8b): below two million in debt
/// (`DAT_00a3b314`) a fifth of the debt is let off, and a debt still as
/// deep is drawn anew, a draw in ten (0x772d38) times 100,000
/// (`DAT_00a3b37c`) less the two million; above a hundred million
/// (`DAT_00a3b2a8`) it gives up a third, then above five million
/// (`DAT_00a3b2e8`) three tenths.
const DEBT_FLOOR: i64 = 2_000_000;
const DEBT_DRAW: u32 = 10;
const DEBT_STEP: i64 = 100_000;
const CASH_RICH: i64 = 100_000_000;
const CASH_WELL: i64 = 5_000_000;

fn trim_cash(team: &mut Team, random: &mut Random) {
    let mut cash = club::<i64>(team, CASH);
    if cash < -DEBT_FLOOR {
        cash = cash.wrapping_add(cash.wrapping_neg() / 5);
        if cash < -DEBT_FLOOR {
            cash = i64::from(random.below(DEBT_DRAW)) * DEBT_STEP - DEBT_FLOOR;
        }
    }
    if cash > CASH_RICH {
        cash -= cash / 3;
    }
    if cash > CASH_WELL {
        cash -= cash / 10 * 3;
    }
    put::<i64>(team, CASH, cash);
}

/// The club's situation for the season (`FUN_0078f841`), its past
/// seasons' bytes as they stand moved on.
fn situation(team: &Team, stadium: Option<u8>) -> u8 {
    let past = team.get::<u8>(PAST_SEASONS[0]);
    let marks = (past & 3) + (past >> 2 & 3) + (past >> 4 & 3);
    let verdict = team.get::<i8>(VERDICT_AT);
    if marks >= 3 {
        2
    } else if team.get::<u8>(PAST_SEASONS[1]) & 0x1f == 0x1f {
        3
    } else if verdict < -3 {
        6
    } else if verdict > 3 {
        7
    } else {
        u8::from(stadium == Some(0))
    }
}

/// One club's standing for the new season, right after its class: the
/// draw in 41 at 0x7736aa and the one in 100 at 0x773a12.
fn open_standing(records: &mut Records, country: u16, number: u16, in_league: bool, random: &mut Random) {
    let Some(team) = records.team(country, number) else { return };
    let level = team.level();
    let clubs = if in_league && level < 10 {
        crate::opponent::League::of(records, country, level).map_or(NO_LEAGUE_CLUBS, |l| l.teams() as i32)
    } else {
        NO_LEAGUE_CLUBS
    };
    let prices = records.globals.fund_prices();
    let index = usize::try_from(records.countries.first_team(usize::from(country))).unwrap_or(0) + usize::from(number);
    let stadium = records.block(&format!("{STADIUMS}[{index}]")).and_then(|b| b.get(STADIUM_OWN).copied());
    let Some(team) = records.team_mut(country, number) else { return };
    // What the club is worth as the season starts: its cash, less
    // its loans, with its deposits (`FUN_00621f0d`).
    let worth = club::<i64>(team, CASH)
        .wrapping_sub(crate::finances::loans(team))
        .wrapping_add(crate::finances::deposits(team, prices));
    put::<i64>(team, SEASON_START_WORTH, worth);
    let mut respect = (clubs - i32::from(team.league_place())) * RESPECT_STEP + RESPECT_FLOOR;
    let forecast = team.get::<u8>(NO_LEAGUE_FORECAST);
    if forecast >= 16 {
        respect += 10;
    } else if forecast < 5 {
        respect -= 10;
    }
    let mut mood = (random.below(MOOD_DRAW) as u8).wrapping_add(MOOD_BASE);
    let flags = team.get::<u16>(SEASON_FLAGS);
    if let Some(&(_, m, r, will)) = SEASON_STANDINGS.iter().find(|s| flags & s.0 != 0) {
        mood = mood.wrapping_add(m as u8);
        respect += i32::from(r);
        if will != 0 {
            let w = team.get::<i16>(WILL_SHIFT).saturating_add(will).clamp(-WILL_MOST, WILL_MOST);
            team.put::<i16>(WILL_SHIFT, w);
        }
    }
    if flags & CUP_WON != 0 {
        mood = mood.wrapping_add(20);
        respect += 10;
    }
    team.set_respect(respect.clamp(0, RESPECT_MOST) as i16);
    team.set_mood(mood);
    team.put::<u8>(SEASON_DRAW, random.below(100) as u8);
    // The seasons' marks move on: one byte two places, the other
    // one, taking a bit for a season of honours.
    team.put::<u8>(PAST_SEASONS[0], team.get::<u8>(PAST_SEASONS[0]) << 2);
    let honours = u8::from(flags & HONOURS != 0);
    team.put::<u8>(PAST_SEASONS[1], team.get::<u8>(PAST_SEASONS[1]) << 1 | honours);
    team.put::<u8>(SITUATION_AT, situation(team, stadium));
}

/// The training flags' team meeting before the next match.
const TEAM_MEETING: u32 = 0x1000;
/// The season's flags of a club promoted or relegated, and what
/// `FUN_0069da17` puts back for it: four words to nought, two bytes to
/// 0xff.
const MOVED: u16 = 4 | 8;
const MOVED_WORDS: [usize; 4] = [0xfe, 0x100, 0x102, 0x104];
const MOVED_BYTES: [usize; 2] = [0x106, 0x107];
/// The human clubs' shirt sales, by slot (`DAT_00a51ea8`).
const SHIRT_SALES: &str = "0xa51ea8";

/// The squad's will as the season opens (`FUN_0069eeeb`, team +0x958):
/// ten times its players' mean morale (club +0xb50's players' +0xca, the
/// record's +0x296) less 900, within nought and 200; a club without
/// players keeps its own.
const WILL_PER_MORALE: i32 = 10;
const WILL_MORALE_OFFSET: i32 = 900;

fn squad_will(records: &Records, country: u16, number: u16) -> Option<i16> {
    let team = records.team(country, number)?;
    let morale: Vec<i32> = team.players().iter().filter_map(|&id| records.player(id)).map(|p| i32::from(p.morale())).collect();
    let count = morale.len() as i32;
    (count > 0).then(|| {
        let sum: i32 = morale.iter().sum();
        ((sum * WILL_PER_MORALE - count * WILL_MORALE_OFFSET) / count).clamp(0, i32::from(WILL_MOST)) as i16
    })
}

fn clear_club_seasons(records: &mut Records) {
    let second_season = records.globals.seasons() > 1;
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let will = squad_will(records, country, number);
            let Some(team) = records.team_mut(country, number) else { continue };
            if let Some(will) = will {
                team.set_will_base(will);
            }
            // A club gone up or down starts afresh at +0xfe … +0x107
            // (`FUN_0069da17`).
            if team.get::<u16>(SEASON_FLAGS) & MOVED != 0 {
                for at in MOVED_WORDS {
                    team.put::<u16>(at, 0);
                }
                for at in MOVED_BYTES {
                    team.put::<u8>(at, 0xff);
                }
            }
            for (at, len) in CLUB_SEASON_ZEROS {
                for k in 0..len {
                    team.put::<u8>(at + k, 0);
                }
            }
            for (at, len) in TEAM_SEASON_ZEROS {
                for k in 0..len {
                    team.put::<u8>(at + k, 0);
                }
            }
            for at in TEAM_SEASON_HALVED {
                team.put::<u8>(at, team.get::<u8>(at) >> 1);
            }
            if second_season {
                team.put::<u8>(SECOND_SEASON_BYTE, (team.get::<u8>(SECOND_SEASON_BYTE) >> 1) & 0xf0);
            }
            let (at, keep) = CLUB_SEASON_FLAGS;
            team.put::<u32>(at, team.get::<u32>(at) & keep);
            for (at, shift, mask) in CLUB_SEASON_SHIFTS {
                team.put::<u8>(at, (team.get::<u8>(at) >> shift) & mask);
            }
            team.put::<u8>(CLUB_SEASON_MARK, 0xff);
            let (at, len) = CLUB_SEASON_CLEARED;
            for k in 0..len {
                team.put::<u8>(at + k, 0);
            }
            let human = usize::from(team.human());
            if !(1..=4).contains(&human) {
                continue;
            }
            let Some(extra) = records.extras.get_mut(human - 1) else { continue };
            for (at, len) in HUMAN_SEASON_CLEARED {
                for k in 0..len {
                    extra.put::<u8>(at + k, 0);
                }
            }
            for (at, len) in HUMAN_CLUB_ZEROS {
                for k in 0..len {
                    extra.put::<u8>(at + k, 0);
                }
            }
            // And its together count (`FUN_0069d684`).
            extra.set_together(0);
            // Each speech's uses for the new season, one per speech from
            // its table byte (`FUN_00515df1` on the open club's +0x11ee).
            crate::team_meeting::seed_uses(extra);
            // A team meeting stands planned before its first match
            // (`FUN_00515df1`: club +0xdf8's 0x1000; the original plans it
            // at every club, the computer clubs' gone by the season's
            // first day by a step not traced).
            if let Some(team) = records.team_mut(country, number) {
                team.set_training_flags(team.training_flags() | TEAM_MEETING);
            }
            // The shirts its players sold start again from none
            // (`FUN_00699351`, emptied, `FUN_006993e0`).
            if let Some(b) = records.block_mut(&format!("{SHIRT_SALES}[{}]", human - 1)) {
                b.fill(0);
            }
            let Some(extra) = records.extras.get_mut(human - 1) else { continue };
            // The fitness trainer's count starts anew (`FUN_00775219`'s
            // `FUN_00632ac1`).
            extra.set_fitness_count(0);
        }
    }
}

fn clear_human_season(records: &mut Records) {
    for n in 0..usize::from(records.globals.humans()) {
        let Some(slot) = records.human_slot(n) else { continue };
        let Some(extra) = records.extras.get_mut(slot) else { continue };
        for (at, len) in HUMAN_SEASON_COUNTERS {
            for k in 0..len {
                extra.put::<u8>(at + k, 0);
            }
        }
    }
}

/// The season's lottery (`DAT_00b5d174`, `FUN_0065e659`): the very first
/// season keeps 1; every one after draws it below 1000 as the opening's
/// last draw (0x65eb36, behind the stars' refill `FUN_0077841a`), long
/// after the bank's rates (`FUN_00648a99`) that open the season's draws.
fn draw_lottery(globals: &mut Globals, random: &mut Random) {
    globals.set_lottery(if globals.seasons() == 1 { 1 } else { random.below(1000) as u16 });
}

/// The counters and the July calendar of the new season, as the original
/// writes them (`FUN_0065e659` and `FUN_00675c1c`).
fn roll_globals(globals: &mut Globals) {
    globals.set_seasons(globals.seasons() + 1);
    let (year, y) = (globals.start_year() + 1, i32::from(globals.start_year()) + 1);
    globals.set_start_year(year);
    globals.set_day(0);
    globals.set_week_start(0);
    globals.set_half_weeks(0);
    globals.set_europe_stage(0);
    globals.set_uefa_round(-1);
    let start = crate::calendar::season_start(y);
    let july = NaiveDate::from_ymd_opt(y, 7, 1).expect("a day early in July");
    let first_day = start.signed_duration_since(july).num_days() as i16;
    globals.set_first_day(first_day);
    globals.set_date([first_day as u16 + 1, 7, u16::try_from(y).unwrap_or(0)]);
    globals.set_day_of_year(start.ordinal0() as u16);
    let leap = y % 4 == 0 && (y % 400 == 0 || y % 100 != 0);
    globals.set_year_days(if leap { 366 } else { 365 });
    // Ten bytes at 0xb5dfb0 back to 0xff, the word at 0xb5dfc4 to nought
    // (`FUN_0065e659`), and 0xb5d1a4 to one (`FUN_0077655c`, for every
    // played country).
    for k in 0..10 {
        globals.put::<u8>(0xb5dfb0 + k, 0xff);
    }
    globals.put::<u16>(0xb5dfc4, 0);
    globals.put::<u16>(0xb5d1a4, 1);
}

/// Settles a club's season (`FUN_006219d2`), of the country `country`,
/// at the tax rate `rate`, with the human [`Manager`] running it when it
/// has one (`Some`, and only then: the club's human byte says so).
pub fn settle(team: &mut Team, mut manager: Option<&mut Manager>, country: usize, rate: u8) {
    let achieved = team.get::<u16>(ACHIEVEMENTS);
    let squad = i32::from(team.player_count() as i16);
    let extras = club::<u8>(team, SPONSOR) != 0 && team.get::<u8>(SPONSOR_FLAGS) & NO_EXTRAS == 0;
    // The bonuses go to the players by the mode (`FUN_0062266a`).
    let bonus = |team: &mut Team, at: usize| {
        let v = club::<i32>(team, at).wrapping_mul(squad);
        match club::<i16>(team, BONUS_MODE) {
            0 => add(team, BONUSES_PAID, v),
            1 => add(team, BONUSES_PAID, v / 2),
            _ => {}
        }
    };
    let extra = |team: &mut Team, at: usize| {
        if extras {
            let v = club::<i32>(team, at);
            add(team, SPONSOR_MONEY, v);
        }
    };
    if achieved & TITLE != 0 {
        bonus(team, TITLE_BONUS);
        extra(team, TITLE_EXTRA);
        pay_premium(team, manager.as_deref_mut());
    }
    if achieved & EUROPE != 0 {
        bonus(team, EUROPE_BONUS);
        extra(team, EUROPE_EXTRA);
    }
    if achieved & PROMOTED != 0 {
        bonus(team, PROMOTED_BONUS);
        extra(team, TITLE_EXTRA);
        pay_premium(team, manager.as_deref_mut());
    }
    if achieved & RELEGATED == 0 {
        bonus(team, LAST_BONUS);
    }
    if country == ENGLAND && team.level() == PRIZE_CLASS {
        let prize = PRIZE_BASE.wrapping_sub(PRIZE_STEP.wrapping_mul(u32::from(team.table_place())));
        let old = club::<u32>(team, PRIZE_MONEY);
        put(team, PRIZE_MONEY, old.wrapping_add(prize));
    }
    // Relegation cuts the main sponsor's money by its percent, in whole
    // hundreds.
    let cut = club::<u8>(team, RELEGATION_CUT);
    if club::<u8>(team, SPONSOR) != 0 && cut != 0 && achieved & RELEGATED != 0 {
        let money = club::<u32>(team, SPONSOR_MONEY);
        put(team, SPONSOR_MONEY, (money / 100).wrapping_mul(100u32.wrapping_sub(u32::from(cut))));
    }
    // The tax on a positive result (`FUN_006218df`).
    let mut left = booked_result(team);
    if left > 0 {
        let tax = (f64::from(rate) * left as f64 / 100.0) as i32;
        let old = club::<u32>(team, TAX);
        put(team, TAX, old.wrapping_add(tax as u32));
        left -= i64::from(tax);
    }
    // A public company pays a fifth of its result, the transfers as sales
    // less purchases, as dividends (`FUN_0061fc61`).
    if team.get::<u8>(PUBLIC) & 1 != 0 {
        let earned = result(team);
        if earned > 0 {
            let dividend = (earned / 5).min(MOST_DIVIDEND);
            add(team, DIVIDENDS, dividend as i32);
            left -= dividend;
        }
    }
    let past: Vec<i64> = PAST_RESULTS.iter().map(|&at| team.get::<i64>(at)).collect();
    team.put(PAST_RESULTS[2], past[1]);
    team.put(PAST_RESULTS[1], past[0]);
    team.put(PAST_RESULTS[0], left);
    let cash = club::<i64>(team, CASH)
        .wrapping_add(left)
        .wrapping_add(i64::from(club::<i32>(team, SHARES_SOLD)));
    put(team, CASH, cash);
}

#[cfg(test)]
mod club_season_tests {
    use super::*;

    /// The human manager's copy of his club's money: on the original's
    /// first day of the new season (NewSeason000) it stands byte for byte
    /// as the club's money block, and the replica's copy over the closed
    /// season's save does the same.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_manager_keeps_his_clubs_money_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let same = |r: &Records| {
            let m = &r.managers[0];
            let team = r.team(m.country(), m.team()).unwrap();
            (0..MONEY_LEN).all(|k| m.get::<u8>(MANAGER_MONEY + k) == club::<u8>(team, CASH + k))
        };
        assert!(same(&load("NewSeason000.an3")));
        let mut ours = load("SeasonEnd364.an3");
        assert!(!same(&ours));
        keep_club_money(&mut ours);
        assert!(same(&ours));
    }

    /// The new season's opening fills the betting office's tournament
    /// lists anew (`FUN_0077713a` at 0x65e811): the European
    /// championship's nations (offer +0x1a94) and the world cup's
    /// (+0x1c66) as many as the original's turn (SeasonEnd364 →
    /// NewSeason000) leaves.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_lists_the_tournaments_nations_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (load("SeasonEnd364.an3"), load("NewSeason000.an3"));
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::new(5);
        open_season_with(&mut ours, &mut random, Some(&data.rules));
        let count = |r: &Records, at: usize| {
            let b = r.block("0x1c65e88").unwrap();
            i16::from_le_bytes([b[at], b[at + 1]])
        };
        for at in [0x1a94, 0x1c66] {
            assert!(count(&theirs, at) > 0, "{at:#x}");
            assert_eq!(count(&ours, at), count(&theirs, at), "{at:#x}");
        }
    }

    /// Every new season, not the first only, draws the merchandises' weeks
    /// of delivery (`FUN_00613f70` at 0x65ea26, before `FUN_0065e659`'s
    /// first-season gate): opening the season after SeasonEnd364 draws a
    /// run of sixty-two below 4, and every kind's weeks are its draw and
    /// one, the fixed ones at one.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn every_new_season_draws_the_merchandise_weeks() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        crate::random::record(true);
        open_season_with(&mut ours, &mut Random::new(7), Some(&data.rules));
        let draws = crate::random::recorded();
        crate::random::record(false);
        let kinds = &data.rules.merchandise.kinds;
        let drawn = kinds.iter().take(crate::merchandise::KINDS).filter(|k| !k.weeks_fixed).count();
        assert_eq!(drawn, 62);
        let start = (0..draws.len().saturating_sub(drawn))
            .find(|&k| draws[k..k + drawn].iter().all(|d| d.range == 4))
            .expect("a run of the weeks' draws");
        let mut run = draws[start..start + drawn].iter();
        let weeks = crate::merchandise::delivery_weeks(&ours);
        for (n, kind) in kinds.iter().take(crate::merchandise::KINDS).enumerate() {
            let want = if kind.weeks_fixed { 1 } else { run.next().unwrap().result as i16 + 1 };
            assert_eq!(weeks[n], want, "kind {n}");
        }
    }

    /// Past the first season the lottery is `FUN_0065e659`'s last draw
    /// (0x65eb36), right behind the merchandises' weeks and before the
    /// managers' year (`FUN_00775219`): the draw after the run of
    /// sixty-two below 4 is the season's lottery below 1000.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_lottery_follows_the_merchandise_weeks() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        crate::random::record(true);
        open_season_with(&mut ours, &mut Random::new(7), Some(&data.rules));
        let draws = crate::random::recorded();
        crate::random::record(false);
        let end = (62..draws.len()).find(|&k| draws[k - 62..k].iter().all(|d| d.range == 4)).expect("the weeks' run");
        assert_eq!((draws[end].range, draws[end].result as u16), (1000, ours.globals.lottery()));
    }

    /// The new season's block as the turn runs it in two (`FUN_006da3a9`):
    /// the head ends on the lottery below 1000 (0x65eb36), so the nations'
    /// offers (`FUN_006b9c81`) draw right behind it, and the managers' year
    /// (`FUN_00775219`) opens the tail.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_head_of_the_new_season_ends_on_the_lottery() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        crate::random::record(true);
        open_season_head(&mut ours, &mut Random::new(7), Some(&data.rules));
        let draws = crate::random::recorded();
        crate::random::record(false);
        let last = draws.last().expect("the head draws");
        assert_eq!((last.range, last.result as u16), (1000, ours.globals.lottery()));
    }

    /// The game's turn draws the season's grounds right behind the
    /// managers' year, before the European cups open and the cups draw
    /// (`FUN_006da3a9`: `FUN_00775219`, `FUN_0078fc80`, then
    /// `FUN_0041bb6c` and `FUN_006cc3ff`).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_grounds_follow_the_managers_year() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::new(7);
        open_season_head(&mut ours, &mut random, Some(&data.rules));
        crate::random::record(true);
        open_season_tail(&mut ours, Some(&data.rules.discipline.mood), &mut random);
        let draws = crate::random::recorded();
        crate::random::record(false);
        let from = |file: &str| draws.iter().position(|d| d.at.file().ends_with(file));
        let grounds = from("year.rs").expect("the grounds' draws");
        assert!(draws[..grounds].iter().all(|d| d.at.file().ends_with("settlement.rs")), "only the managers' year before");
        let main = u8::try_from(ours.globals.main_country()).unwrap();
        let teams = crate::opponent::League::of(&ours, main.into(), 0).unwrap().teams() as u32;
        assert_eq!(draws[grounds].range, teams, "the main country's supercup first");
        assert!(from("cup_draw.rs").is_some_and(|k| k > grounds), "the cups' draw past the grounds");
    }

    /// Past the first season the clubs of the countries not played open
    /// their season as the original's turn (SeasonEnd364 → NewSeason000)
    /// leaves them: five million in cash, goals one and one, their class
    /// and their ticket prices; each club draws its tactics in 3, its mood
    /// in 41 and its draw in 100 first (`FUN_00774963`).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_clubs_not_played_open_their_season_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (load("SeasonEnd364.an3"), load("NewSeason000.an3"));
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let rules = crate::season::Rules::load(&exe).unwrap();
        crate::random::record(true);
        let mut random = Random::from_state(1, 1);
        open_kept(&mut ours, &rules, &mut random);
        let draws = crate::random::recorded();
        crate::random::record(false);
        assert_eq!(draws.iter().take(3).map(|d| d.range).collect::<Vec<_>>(), [3, 41, 100]);
        let mut clubs = 0;
        for country in 1..crate::first_season::KEPT_COUNTRIES {
            if ours.globals.played(country as i16) {
                continue;
            }
            for number in 0..ours.countries.team_count(usize::from(country)).max(0) as u16 {
                let (x, y) = (ours.team(country, number).unwrap(), theirs.team(country, number).unwrap());
                assert_eq!(club::<i64>(x, CASH), CASH_WELL, "{country}/{number}");
                for at in KEPT_GOALS.into_iter().chain([CLASS_AT, 0x49c + crate::finances::CLUB_TO_TEAM, 0x4ba + crate::finances::CLUB_TO_TEAM]) {
                    assert_eq!(x.get::<u8>(at), y.get::<u8>(at), "{country}/{number} +{at:#x}");
                }
                clubs += 1;
            }
        }
        assert!(clubs > 100, "{clubs} clubs");
    }

    /// Over the original's turn (SeasonEnd364 → NewSeason000) the clears
    /// of every played club's new season leave its team bytes as the
    /// original's — the season's fields put to nought, the flags kept, the
    /// shifted bytes, +0x2ca to +0x2e2 and +0x312 —, and the human club's
    /// extra data where they reach: the gates and incomes by game, the
    /// goals by the minute, the two tables and the fitness count.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_clubs_clear_their_season_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (load("SeasonEnd364.an3"), load("NewSeason000.an3"));
        ours.globals.set_seasons(2);
        // The season's flags as the original's turn set them.
        let mut moved = 0;
        for country in crate::opponent::played_nations(&theirs) {
            for number in 0..theirs.countries.team_count(usize::from(country)).max(0) as u16 {
                let flags = theirs.team(country, number).unwrap().get::<u16>(SEASON_FLAGS);
                moved += i32::from(flags & MOVED != 0);
                ours.team_mut(country, number).unwrap().put::<u16>(SEASON_FLAGS, flags);
            }
        }
        assert!(moved > 20, "{moved} clubs moved");
        clear_club_seasons(&mut ours);
        // The clubs gone up or down start afresh at +0xfe … +0x107 as the
        // original's (their flags as the original's turn set them).
        for country in crate::opponent::played_nations(&theirs) {
            for number in 0..theirs.countries.team_count(usize::from(country)).max(0) as u16 {
                let y = theirs.team(country, number).unwrap();
                if y.get::<u16>(SEASON_FLAGS) & MOVED == 0 {
                    continue;
                }
                let x = ours.team(country, number).unwrap();
                if x.get::<u16>(SEASON_FLAGS) & MOVED == 0 {
                    continue;
                }
                for at in MOVED_WORDS {
                    assert_eq!(x.get::<u16>(at), y.get::<u16>(at), "{country}/{number} +{at:#x}");
                }
                for at in MOVED_BYTES {
                    assert_eq!(x.get::<u8>(at), y.get::<u8>(at), "{country}/{number} +{at:#x}");
                }
            }
        }
        // A team meeting planned at the human club alone, as the
        // original's first day has it.
        for country in crate::opponent::played_nations(&theirs) {
            for number in 0..theirs.countries.team_count(usize::from(country)).max(0) as u16 {
                let (x, y) = (ours.team(country, number).unwrap(), theirs.team(country, number).unwrap());
                assert_eq!(x.training_flags() & TEAM_MEETING, y.training_flags() & TEAM_MEETING, "{country}/{number}");
            }
        }
        // The human club's shirt sales stand emptied as the original's.
        for slot in 0..4 {
            let name = format!("{SHIRT_SALES}[{slot}]");
            assert_eq!(ours.block(&name), theirs.block(&name), "{name}");
        }
        let mut clubs = 0;
        for country in crate::opponent::played_nations(&theirs) {
            for number in 0..theirs.countries.team_count(usize::from(country)).max(0) as u16 {
                let (x, y) = (ours.team(country, number).unwrap(), theirs.team(country, number).unwrap());
                assert_eq!(x.get::<u8>(CLUB_SEASON_MARK), y.get::<u8>(CLUB_SEASON_MARK), "{country}/{number}");
                // +0x125 takes the pre-season tournaments' marks after
                // (`FUN_007719a6`), and a human club's flags a bit of its
                // own: neither built.
                let (at, len) = CLUB_SEASON_CLEARED;
                let flags = if y.human() == 0 { 4 } else { 0 };
                let ranges = CLUB_SEASON_ZEROS.into_iter().filter(|&(at, _)| at != 0x125);
                let ranges = ranges.chain([(at, len), (CLUB_SEASON_FLAGS.0, flags)]);
                let ranges = ranges.chain(CLUB_SEASON_SHIFTS.map(|(at, _, _)| (at, 1)));
                let ranges = ranges.chain(TEAM_SEASON_ZEROS).chain(TEAM_SEASON_HALVED.map(|at| (at, 1)));
                for (at, len) in ranges {
                    for k in at..at + len {
                        assert_eq!(x.get::<u8>(k), y.get::<u8>(k), "{country}/{number} +{k:#x}");
                    }
                }
                assert_eq!(x.get::<u8>(SECOND_SEASON_BYTE), y.get::<u8>(SECOND_SEASON_BYTE), "{country}/{number}");
                clubs += 1;
            }
        }
        assert!(clubs > 200);
        // The squad's will (`FUN_0069eeeb`): ten times the mean morale
        // less 900, truncated, within nought and 200. (The original's
        // turn moves the morale after it, so the kept save cannot check
        // the club's own.)
        let (country, number) = (crate::opponent::played_nations(&ours)[0], 0);
        let ids = ours.team(country, number).unwrap().players();
        let n = ids.len() as i32;
        assert!(n > 1);
        for (k, &id) in ids.iter().enumerate() {
            ours.player_mut(id).unwrap().set_morale(if k == 0 { 120 } else { 100 });
        }
        assert_eq!(squad_will(&ours, country, number), Some((100 + 200 / n) as i16));
        clear_club_seasons(&mut ours);
        assert_eq!(ours.team(country, number).unwrap().will_base(), (100 + 200 / n) as i16);
        for &id in &ids {
            ours.player_mut(id).unwrap().set_morale(80);
        }
        assert_eq!(squad_will(&ours, country, number), Some(0));
        // And the speech uses the new season lays, table byte per
        // speech, its own slot as it stood (`FUN_00515df1`).
        let (x, y) = (&ours.extras[0], &theirs.extras[0]);
        assert_eq!(x.meeting_uses(), y.meeting_uses(), "the meeting uses");
        for (at, len) in HUMAN_SEASON_CLEARED.into_iter().chain(HUMAN_CLUB_ZEROS).chain([(0xb90, 2), (0x2564, 2)]) {
            for k in at..at + len {
                assert_eq!(x.get::<u8>(k), y.get::<u8>(k), "extra +{k:#x}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Team {
        Team::new(&[0; Team::SIZE]).unwrap()
    }

    /// A computer club's cash as its season opens (`FUN_00772bee`'s
    /// start): a fifth of a deep debt let off, one still as deep drawn
    /// anew in ten steps of 100,000 from two million down; a third off
    /// above a hundred million, then three tenths off above five.
    #[test]
    fn a_computer_clubs_cash_is_brought_within_bounds() {
        let trimmed = |cash: i64, seed: u64| {
            let mut t = team();
            put::<i64>(&mut t, CASH, cash);
            let mut random = Random::new(seed);
            trim_cash(&mut t, &mut random);
            club::<i64>(&t, CASH)
        };
        assert_eq!(trimmed(-2_400_000, 1), -1_920_000);
        assert_eq!(trimmed(1_000_000, 1), 1_000_000);
        assert_eq!(trimmed(6_000_000, 1), 4_200_000);
        assert_eq!(trimmed(150_000_000, 1), 70_000_000);
        let mut random = Random::new(3);
        let drawn = i64::from(random.below(10)) * 100_000 - 2_000_000;
        assert_eq!(trimmed(-9_000_000, 3), drawn);
    }

    /// The season start's comparison of kits (`FUN_0075b6c0`): Union's
    /// away kit of pattern 0 is the same as itself, its two-coloured home
    /// kit of pattern 2 is not even unchanged, one of a single colour is;
    /// a pattern or a colour changed is not.
    #[test]
    fn a_two_coloured_kit_never_stands_as_it_stood() {
        let (home, away) = ([0x21, 1, 1, 0], [0x0b; 4]);
        assert!(same_kit(away, away));
        assert!(!same_kit(home, home));
        assert!(same_kit([0x23, 0, 0, 3], [0x23, 5, 5, 3]));
        assert!(!same_kit([0x23, 0, 0, 3], [0x33, 0, 0, 3]));
        assert!(!same_kit(away, [0x0c, 0x0b, 0x0b, 0x0b]));
        assert!(same_kit(away, [0x0b, 0, 0, 0]), "pattern 0 reads the first colour alone");
    }

    /// A champion of 20 men in mode 0 with a sponsor: the title bonus for
    /// each man and the sponsor's extra, the last bonus as it stays up, the
    /// tax at 29 % on the result, and the result joins the past ones and
    /// the cash with the shares sold.
    #[test]
    fn a_champion_is_paid_and_taxed() {
        let mut t = team();
        t.set_player_count(20);
        t.put::<u16>(ACHIEVEMENTS, TITLE);
        put::<u8>(&mut t, SPONSOR, 1);
        put::<i32>(&mut t, TITLE_BONUS, 10_000);
        put::<i32>(&mut t, LAST_BONUS, 1_000);
        put::<i32>(&mut t, TITLE_EXTRA, 500_000);
        put::<i64>(&mut t, CASH, 1_000_000);
        put::<i32>(&mut t, SHARES_SOLD, 7);
        for (k, &at) in PAST_RESULTS.iter().enumerate() {
            t.put::<i64>(at, k as i64 + 1);
        }
        let before = booked_result(&t);
        settle(&mut t, None, 14, 29);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 20 * 10_000 + 20 * 1_000);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 500_000);
        let result = before + 500_000 - 220_000;
        let tax = (29.0 * result as f64 / 100.0) as i64;
        assert!(result > 0, "{result}");
        assert_eq!(i64::from(club::<u32>(&t, TAX)), tax);
        assert_eq!(t.get::<i64>(PAST_RESULTS[0]), result - tax);
        assert_eq!((t.get::<i64>(PAST_RESULTS[1]), t.get::<i64>(PAST_RESULTS[2])), (1, 2));
        assert_eq!(club::<i64>(&t, CASH), 1_000_000 + result - tax + 7);
    }

    /// A relegated club's sponsor pays its cut, no last bonus is paid and a
    /// loss pays no tax; the halving mode halves what bonuses are left.
    #[test]
    fn relegation_cuts_the_sponsor_and_a_loss_pays_no_tax() {
        let mut t = team();
        t.set_player_count(10);
        t.put::<u16>(ACHIEVEMENTS, RELEGATED | PROMOTED);
        put::<u8>(&mut t, SPONSOR, 1);
        put::<u8>(&mut t, RELEGATION_CUT, 40);
        put::<i16>(&mut t, BONUS_MODE, 1);
        put::<i32>(&mut t, PROMOTED_BONUS, 1_001);
        put::<i32>(&mut t, LAST_BONUS, 50_000);
        put::<i32>(&mut t, SPONSOR_MONEY, 1_000_050);
        put::<i32>(&mut t, BONUSES_PAID, 9_000_000);
        settle(&mut t, None, 14, 29);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 9_000_000 + 10 * 1_001 / 2);
        // The extra for the promotion, then the cut in whole hundreds.
        assert_eq!(club::<u32>(&t, SPONSOR_MONEY), (1_000_050 + 0) / 100 * 60);
        assert!(t.get::<i64>(PAST_RESULTS[0]) < 0);
        assert_eq!(club::<u32>(&t, TAX), 0);
    }

    /// England's first class gets its prize money by place; a public club
    /// pays a fifth of its result after tax as dividends.
    #[test]
    fn english_prize_money_and_dividends() {
        let mut t = team();
        t.set_level(PRIZE_CLASS);
        t.set_table_place(3);
        t.put::<u16>(ACHIEVEMENTS, RELEGATED);
        t.put::<u8>(PUBLIC, 1);
        settle(&mut t, None, ENGLAND, 0);
        let prize = 2_000_000 - 300_000;
        assert_eq!(club::<u32>(&t, PRIZE_MONEY), prize);
        assert_eq!(club::<i32>(&t, DIVIDENDS), prize as i32 / 5);
        assert_eq!(t.get::<i64>(PAST_RESULTS[0]), i64::from(prize - prize / 5));
    }

    /// A champion that also went up pays its human manager his premium
    /// twice, once for the title and once for the promotion (`FUN_006228c0`),
    /// into his own money and into the bonuses the club has paid; the
    /// premium sits on top of what the players get.
    #[test]
    fn a_human_manager_gets_a_premium_for_a_title_and_for_a_promotion() {
        let mut t = team();
        t.set_player_count(2);
        t.set_humans([0, 3]);
        t.put::<u16>(ACHIEVEMENTS, TITLE | PROMOTED);
        put::<i32>(&mut t, TITLE_BONUS, 1_000);
        put::<i32>(&mut t, PROMOTED_BONUS, 500);
        let mut m = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        m.set_title_premium(45_000);
        m.set_cash(100);
        let players = 2 * 1_000 + 2 * 500;
        settle(&mut t, Some(&mut m), 14, 0);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), players + 2 * 45_000);
        assert_eq!(m.cash(), 100 + 2 * 45_000);
        // The same club without a human manager keeps the players' share.
        let mut t = team();
        t.set_player_count(2);
        t.put::<u16>(ACHIEVEMENTS, TITLE | PROMOTED);
        put::<i32>(&mut t, TITLE_BONUS, 1_000);
        put::<i32>(&mut t, PROMOTED_BONUS, 500);
        settle(&mut t, None, 14, 0);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), players);
    }

    /// The premium for the class goal waits for the place to reach the
    /// class the manager set (`FUN_0062292a`).
    #[test]
    fn the_goal_premium_waits_for_the_class() {
        let mut t = team();
        let mut m = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        m.set_goal_class(3);
        m.set_goal_premium(22_500);
        reach_the_goal(&mut m, &mut t, 2);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 0);
        assert_eq!(m.cash(), 0);
        reach_the_goal(&mut m, &mut t, 3);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 22_500);
        assert_eq!(m.cash(), 22_500);
    }

    /// The sponsor's attendance contract pays its bonus once the season's
    /// average home gate reaches what it asks for: the gates of the home
    /// games played, shared over the league's other teams. Without a
    /// sponsor, or with the flag that stops the extras, nothing goes.
    #[test]
    fn the_attendance_bonus_needs_the_average_gate() {
        let mut t = team();
        t.set_home_games(2);
        // The season's two home gates, the rows of team +0x264.
        t.put::<i32>(0x264, 30_000);
        t.put::<i32>(0x268, 20_000);
        put::<u8>(&mut t, SPONSOR, 1);
        put::<i32>(&mut t, ATTENDANCE, 4_000);
        put::<i32>(&mut t, ATTENDANCE_BONUS, 1_150_000);
        // Eleven teams: 50000 to eleven less than them, 5000 each.
        attendance_bonus(&mut t, 50_000, 11);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 1_150_000);
        // A bigger league asks more than the club brings.
        attendance_bonus(&mut t, 50_000, 21);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 1_150_000);
        // The flag stops it, the missing sponsor too.
        let mut t = team();
        put::<u8>(&mut t, SPONSOR, 1);
        t.put::<u8>(SPONSOR_FLAGS, NO_EXTRAS);
        put::<i32>(&mut t, ATTENDANCE, 0);
        put::<i32>(&mut t, ATTENDANCE_BONUS, 1_150_000);
        attendance_bonus(&mut t, 50_000, 11);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 0);
    }

    /// A cup round pays the contract's cup premium into the manager's own
    /// money and the club's bonuses, and the main sponsor its extra for a
    /// round reached (`FUN_006cebcd`); the final won adds the premium for a
    /// title and the sponsor's second extra (`FUN_006cec7f`). The club's
    /// trainer byte guards the premium, the sponsor's flag the extras, and
    /// a club the game runs gets neither.
    #[test]
    fn a_cup_round_pays_its_premium_and_the_sponsor_extra() {
        let mut t = team();
        t.set_humans([3, 3]);
        put::<u8>(&mut t, SPONSOR, 1);
        put::<i32>(&mut t, CUP_ROUND_EXTRA, 95_000);
        put::<i32>(&mut t, CUP_FINAL_EXTRA, 560_000);
        let mut m = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        m.set_cup_premium(6_000);
        m.set_title_premium(45_000);
        m.set_cash(100);
        cup_round(&mut t, Some(&mut m), false);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 6_000);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 95_000);
        assert_eq!(m.cash(), 6_100);
        // The final won pays both on top: the premium for a title and the
        // second extra, the round's own share a second time as well.
        cup_round(&mut t, Some(&mut m), true);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 2 * 6_000 + 45_000);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 2 * 95_000 + 560_000);
        assert_eq!(m.cash(), 100 + 2 * 6_000 + 45_000);
        // A club with a manager and no trainer keeps the premium back but
        // still gets the title's premium; the sponsor's flag stops extras.
        let mut t = team();
        t.set_humans([0, 3]);
        put::<u8>(&mut t, SPONSOR, 1);
        t.put::<u8>(SPONSOR_FLAGS, NO_EXTRAS);
        put::<i32>(&mut t, CUP_ROUND_EXTRA, 95_000);
        let mut m = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        m.set_cup_premium(6_000);
        m.set_title_premium(45_000);
        cup_round(&mut t, Some(&mut m), true);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 45_000);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 0);
        assert_eq!(m.cash(), 45_000);
        // A club the game runs has no human to premium, but its sponsor's
        // extras still go.
        let mut t = team();
        put::<u8>(&mut t, SPONSOR, 1);
        put::<i32>(&mut t, CUP_ROUND_EXTRA, 95_000);
        put::<i32>(&mut t, CUP_FINAL_EXTRA, 560_000);
        cup_round(&mut t, None, true);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 0);
        assert_eq!(club::<i32>(&t, SPONSOR_MONEY), 95_000 + 560_000);
    }

    /// England's 47th club, an amateur one past its 26 teams, coming
    /// through a cup round is paid as its blank club object: the team its
    /// number points to past England's keeps its sponsor's money.
    #[test]
    #[ignore = "reads the kept saves beside $ANSTOSS3_DIR"]
    fn an_amateur_club_through_a_cup_round_pays_no_team_past_its_country() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let past = records.team_index(16, 47).unwrap();
        let team = &mut records.teams[past];
        put::<u8>(team, SPONSOR, 1);
        team.put::<u8>(SPONSOR_FLAGS, 0);
        put::<i32>(team, CUP_ROUND_EXTRA, 690_000);
        let before = records.teams[past].clone();
        cup_premium(&mut records, 16, 47, false);
        assert!(records.teams[past] == before, "the next country's team untouched");
        assert_eq!(club::<i32>(records.team(16, 47).unwrap(), SPONSOR_MONEY), 0);
    }

    /// The row the archive keeps of a season, measured on the original:
    /// 1.FC Union Berlin's 2025 season, its last day's save
    /// (SeasonEnd364) against the row the first day after keeps
    /// (NewSeason000) — third of the first class, 53 points of fifteen
    /// wins and eight draws at three apiece, 41 to 33 goals, a squad of
    /// 216 and a result of 443.568. What no four bytes hold the original
    /// ends at two thousand million, both ways; a season never settled
    /// stands at its sentinel.
    #[test]
    fn the_archive_keeps_the_season_measured() {
        let mut t = team();
        t.set_country(14);
        t.set_table_place(3);
        t.set_record([15, 8, 11]);
        t.set_goals([41, 33]);
        t.set_squad_strength(216);
        t.put(PAST_RESULTS[0], 443_568i64);
        assert_eq!(
            balance_row(&t, 14, 2025, 3),
            SeasonBalance {
                year: 2025,
                league: 0,
                place: 3,
                points: 53,
                goals: [41, 33],
                strength: 216,
                result: 443_568,
            }
        );
        t.put(PAST_RESULTS[0], 2_100_000_000i64);
        assert_eq!(balance_row(&t, 14, 2025, 3).result, 2_000_000_000);
        t.put(PAST_RESULTS[0], -2_100_000_000i64);
        assert_eq!(balance_row(&t, 14, 2025, 3).result, -2_000_000_000);
        t.put(PAST_RESULTS[0], -1i64);
        assert_eq!(balance_row(&t, 14, 2025, 3).result, -1);
        // The class the row keeps is the league's own, and only the main
        // country's leagues have one.
        t.set_level(2);
        assert_eq!(balance_row(&t, 14, 2025, 3).league, 2);
        t.set_level(4);
        assert_eq!(balance_row(&t, 14, 2025, 3).league, 2);
        t.set_country(21);
        assert_eq!(balance_row(&t, 14, 2025, 3).league, 0);
    }

    /// One club stands with both blocks of season fields at nought, the
    /// eight dwords behind them gone and the sales plan's rows all its
    /// first; the cash between the blocks and the fields at +0x490 keep
    /// their season's values.
    #[test]
    fn a_cleared_club_keeps_its_cash_and_copies_its_first_plan_row() {
        let mut t = team();
        put::<i64>(&mut t, CASH, 4_430_000);
        put::<i32>(&mut t, PRIZE_MONEY, 1_700_000);
        put::<i32>(&mut t, BONUSES_PAID, 3_536_800);
        put::<i32>(&mut t, 0x120, 12_000);
        put::<i32>(&mut t, 0x124, 8_900);
        put::<u32>(&mut t, CLEARED_DWORDS, 909);
        put::<u32>(&mut t, 0x48c, 707);
        t.put::<u8>(0x490 + CLUB_TO_TEAM, 20);
        t.put::<u8>(0x494 + CLUB_TO_TEAM, 3);
        for c in 0..5 {
            put::<i16>(&mut t, PLAN_ROWS[0] + c * 2, 15 + c as i16);
        }
        clear_club(&mut t, None);
        assert_eq!(club::<i64>(&t, CASH), 4_430_000);
        assert_eq!(club::<i32>(&t, PRIZE_MONEY), 0);
        assert_eq!(club::<i32>(&t, BONUSES_PAID), 0);
        assert_eq!((club::<i32>(&t, 0x120), club::<i32>(&t, 0x124)), (0, 0));
        assert_eq!((club::<u32>(&t, CLEARED_DWORDS), club::<u32>(&t, 0x48c)), (0, 0));
        assert_eq!(
            (t.get::<u8>(0x490 + CLUB_TO_TEAM), t.get::<u8>(0x494 + CLUB_TO_TEAM)),
            (20, 3)
        );
        for c in 0..5 {
            assert_eq!(club::<i16>(&t, PLAN_ROWS[0] + c * 2), 15, "row {c}");
        }
    }

    /// The new season clears the bookings of the countries played —
    /// measured on the original: its last day before the season end
    /// (SeasonEnd364) against its first day after (NewSeason000). Of
    /// the main country and the more ones stand the prize money and the
    /// team bonuses at nought for every club of every league, the human
    /// club among them; the dwords behind the blocks, +0x498, +0x492 at
    /// fifty, +0x9ec, the sales plan's rows and the plan's band, its cost
    /// and the sums standing on the club alone agree as well, while the clubs of all other countries
    /// keep their season's fields. The attendance plan agrees too: the
    /// home games of the season at +0x92e for every club, and the human
    /// club's plan computed back (22 000 at Union, 17 home games of
    /// 374 204 gates); the ticket target and the class template's money
    /// the replica leaves at nought.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_clears_the_bookings_of_the_countries_played() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut closed, opened) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let played: Vec<usize> = closed
            .teams
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.country() != 0 && closed.globals.played(i16::from(t.country()))
            })
            .map(|(i, _)| i)
            .collect();
        assert_eq!(played.len(), 212, "the four countries' clubs");
        let cash: Vec<i64> = played.iter().map(|&i| club::<i64>(&closed.teams[i], CASH)).collect();
        // The season's end keeps the gates and home games first; the new
        // season clears the clubs' own fields — the gates among them —
        // before the bookings, as the opening runs them.
        crate::statistics::close_tables(&mut closed);
        clear_club_seasons(&mut closed);
        // The new season's leagues and the season's flags as the
        // original's turn set them.
        for &i in &played {
            let (level, flags) = (opened.teams[i].level(), opened.teams[i].get::<u16>(FLAGS_AT));
            closed.teams[i].set_level(level);
            closed.teams[i].put::<u16>(FLAGS_AT, flags);
        }
        // The new season is counted before the walk (`open_season`).
        closed.globals.set_seasons(opened.globals.seasons());
        clear_bookings(&mut closed, &mut Random::new(1));
        // The human club clears at its own season start (`FUN_006720d8`).
        for &i in &played {
            if closed.teams[i].humans()[1] != 0 {
                start_human_season(&mut closed, i, &mut Random::new(1));
            }
        }
        for (k, &i) in played.iter().enumerate() {
            let (a, b) = (&closed.teams[i], &opened.teams[i]);
            // A promoted club in debt gets fresh cash ([`refund_promoted`]),
            // as the original's promoted clubs of the third and fourth level
            // stand at 300 000 to 600 000.
            let refunded = a.get::<u16>(FLAGS_AT) & PROMOTED != 0 && a.country() == GERMANY && a.level() >= 2;
            if refunded && cash[k] < 0 {
                let fresh = club::<i64>(a, CASH);
                assert!(fresh % 100_000 == 0 && (300_000..=700_000).contains(&fresh), "team {i} fresh cash {fresh}");
            } else {
                assert_eq!(club::<i64>(a, CASH), cash[k], "team {i} keeps its cash");
            }
            for at in [0x248, 0x288] {
                assert_eq!(
                    (club::<i32>(a, at), club::<i32>(b, at)),
                    (0, 0),
                    "team {i} +{at:#x} stands cleared"
                );
            }
            if a.humans() == [0, 0] {
                assert_eq!(
                    (club::<i32>(a, 0x120), club::<i32>(b, 0x120)),
                    (0, 0),
                    "team {i} +0x120 stands cleared"
                );
            } else {
                // The human club's plan the original computes back for
                // the new season (22 000 at Union): the replica's agrees.
                assert_eq!(club::<i32>(a, 0x120), club::<i32>(b, 0x120), "team {i} +0x120");
            }
            assert_eq!(
                a.get::<u16>(DIVISOR_AT),
                b.get::<u16>(DIVISOR_AT),
                "team {i} +0x92e the home games"
            );
            for k in 0..8 {
                let at = CLEARED_DWORDS + k * 4;
                assert_eq!(club::<u32>(a, at), club::<u32>(b, at), "team {i} +{at:#x}");
            }
            assert_eq!(club::<u32>(a, CLEARED_498), club::<u32>(b, CLEARED_498), "team {i} +0x498");
            assert_eq!(club::<u16>(a, FIFTY_AT), club::<u16>(b, FIFTY_AT), "team {i} +0x492");
            assert_eq!(a.get::<u32>(TEAM_9EC), b.get::<u32>(TEAM_9EC), "team {i} +0x9ec");
            for at in PLAN_ROWS {
                for c in 0..5 {
                    let at = at + c * 2;
                    assert_eq!(club::<i16>(a, at), club::<i16>(b, at), "team {i} +{at:#x}");
                }
            }
            // The plan's band, its cost and the sums standing on the club.
            assert_eq!(club::<u16>(a, 0x1f9), club::<u16>(b, 0x1f9), "team {i} +0x1f9");
            for at in [0x170, 0x138, 0x13c, 0x240, 0x244] {
                assert_eq!(club::<i32>(a, at), club::<i32>(b, at), "team {i} +{at:#x}");
            }
        }
        for i in 0..closed.teams.len() {
            if closed.teams[i].country() == 0 || played.contains(&i) {
                continue;
            }
            for block in BOOKED_BLOCKS {
                for k in 0..BOOKED_LEN / 4 {
                    let at = block + k * 4;
                    // One field the season-end chain writes for every
                    // club, even those of the countries not played —
                    // its money the replica has not built.
                    if at == 0x258 {
                        continue;
                    }
                    assert_eq!(
                        club::<u32>(&closed.teams[i], at),
                        club::<u32>(&opened.teams[i], at),
                        "team {i} of country {} keeps +{at:#x}",
                        closed.teams[i].country()
                    );
                }
            }
        }
    }

    /// The human club's season start against the original's (the kept
    /// pair: SeasonEnd364's plan, NewSeason000's club as its season start
    /// found it — the season block it kept as the last — and the
    /// contracts its talks and preparation came out with): the closing
    /// season's other costs kept as the original's, and once the plan's
    /// rest ran every byte from the plan at +0x120 to the season's block's
    /// end at +0x5f8 as the original's, but the draws — +0x1b0 one of its
    /// twenty thousands off for each of the manager's standing, the price
    /// at +0x4ec within its five, +0x4fc a fifth below thirty —; the
    /// season's result on the Kassenstand curve as its last.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_human_club_plans_its_season_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (closed, theirs, mut ours) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("NewSeason000.an3"));
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let tables = crate::forecast::ForecastTables::load(&exe).unwrap();
        let i = theirs.teams.iter().position(|t| t.humans()[1] != 0 && theirs.globals.played(i16::from(t.country()))).unwrap();
        let m = manager_of(&theirs, i).unwrap();
        let last = crate::finances::LAST_SEASON_BLOCK;
        for at in CASH..CASH + 0x3e8 {
            put::<u8>(&mut ours.teams[i], at, theirs.extras[m].get::<u8>(last + at - CASH));
        }
        for at in 0x120..CASH {
            put::<u8>(&mut ours.teams[i], at, club::<u8>(&closed.teams[i], at));
        }
        // The staff the preparation replaced, as they stood then.
        let (co, second) = (closed.teams[i].co_trainer(), closed.teams[i].second_coach());
        ours.teams[i].set_co_trainer(co);
        ours.teams[i].set_second_coach(second);
        let then = person_salary(&closed, co);
        ours.persons[co as usize].put::<i32>(PERSON_SALARY, then);
        let name = format!("{OTHER_PERSONS}[{second}]");
        let then = closed.block(&name).unwrap().to_vec();
        ours.block_mut(&name).unwrap().copy_from_slice(&then);
        let cash_weeks = theirs.extras[m].cash_weeks().len();
        start_human_season(&mut ours, i, &mut Random::new(1));
        assert_eq!(ours.extras[m].get::<i32>(last + 0xb0), theirs.extras[m].get::<i32>(last + 0xb0), "the kept other costs");
        // The talks' and the preparation's outcome: the fallback sponsor,
        // the contracts, the European television, the staff.
        let contracts = (0x4e8..0x5b8).filter(|at| !(0x4ec..0x508).contains(at)).chain(0x5e8..0x5f4);
        for at in contracts {
            put::<u8>(&mut ours.teams[i], at, club::<u8>(&theirs.teams[i], at));
        }
        ours.teams[i].set_co_trainer(theirs.teams[i].co_trainer());
        ours.teams[i].set_second_coach(theirs.teams[i].second_coach());
        finish_human_season(&mut ours, i, &mut Random::new(2), Some(&tables), None);
        let (a, b) = (&ours.teams[i], &theirs.teams[i]);
        let drawn = [0x1b0, 0x4ec, 0x4fc];
        for at in (0x120..0x5f8).filter(|at| !drawn.iter().any(|&d| (d..d + 4).contains(at))) {
            assert_eq!(club::<u8>(a, at), club::<u8>(b, at), "+{at:#x}");
        }
        let standing = theirs.managers[m].standing();
        let stadium = club::<i32>(b, 0x1b0);
        assert!((0..=standing).any(|k| stadium == 400_000 - 20_000 * k), "+0x1b0 {stadium}");
        let (price, base) = (club::<i32>(b, 0x4ec), price_base(b, usize::from(theirs.countries.cup_system(usize::from(b.country())))));
        assert!((base..=base + 5).contains(&price), "+0x4ec {price} over {base}");
        assert!(club::<u16>(b, 0x4fc) % 5 == 0 && club::<u16>(b, 0x4fc) < 30);
        let weeks = ours.extras[m].cash_weeks();
        assert_eq!((weeks.len(), weeks.last()), ((cash_weeks + 1).min(50), theirs.extras[m].cash_weeks().last()));
    }

    /// The counters and the calendar of the new season: one season more,
    /// the start year on, the day's fields at nought, the leagues' pair
    /// of Europe as the league init leaves it, and the new season's own
    /// first day of July, day of the year and length — the leap year
    /// counted on the start year itself (`FUN_0065e659`, `FUN_00675c1c`,
    /// `FUN_00675e65`); the lottery stands at 1 for the very first
    /// season and is drawn below 1000 for every one after.
    #[test]
    fn the_new_season_rolls_the_counters_and_the_calendar() {
        let mut g = Globals::new(&vec![0; Globals::SIZE]).unwrap();
        g.set_seasons(0);
        g.set_start_year(1997);
        roll_globals(&mut g);
        draw_lottery(&mut g, &mut Random::new(7));
        assert_eq!((g.seasons(), g.lottery()), (1, 1), "the first season keeps its 1");
        for (seasons, start, first_day, date, day_of_year, year_days) in [
            (1u16, 2025u16, 5i16, [6u16, 7, 2026], 186u16, 365u16),
            (2, 2027, 1, [2, 7, 2028], 183, 366),
        ] {
            g.set_seasons(seasons);
            g.set_start_year(start);
            g.set_day(364);
            g.set_week_start(3);
            g.set_half_weeks(2);
            g.set_europe_stage(4);
            g.set_uefa_round(7);
            roll_globals(&mut g);
            draw_lottery(&mut g, &mut Random::new(7));
            assert_eq!((g.seasons(), g.start_year()), (seasons + 1, start + 1));
            assert_eq!((g.day(), g.week_start(), g.half_weeks()), (0, 0, 0));
            assert_eq!(
                (g.first_day(), g.date(), g.day_of_year(), g.year_days()),
                (first_day, date, day_of_year, year_days),
                "the season of {}",
                start + 1
            );
            assert_eq!((g.europe_stage(), g.uefa_round()), (0, -1));
            assert!(g.lottery() < 1000, "a lottery drawn for the season after");
        }
    }

    /// The human club's season counters over the original's pair: SeasonEnd364
    /// cleared by the replica stands as NewSeason000 keeps them, all at
    /// nought — among them the season's training units, which would
    /// otherwise count on season after season.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_clears_the_human_clubs_counters_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let slot = ours.human_slot(0).unwrap();
        assert!(ours.extras[slot].season_units().iter().any(|&u| u != 0), "the closing season trained");
        clear_human_season(&mut ours);
        for (at, len) in HUMAN_SEASON_COUNTERS {
            for k in at..at + len {
                assert_eq!(ours.extras[slot].get::<u8>(k), theirs.extras[slot].get::<u8>(k), "extra +{k:#x}");
            }
        }
    }

    /// The human managers' season end over the original's pair: a year
    /// more as a trainer, and in mode 9 his standing two down on an
    /// average mark of 67.76, as NewSeason000 keeps them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_closes_the_managers_season_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        close_managers(&mut ours, &mut Random::new(3));
        let (x, y) = (&ours.managers[0], &theirs.managers[0]);
        assert_eq!(x.trainer_years(), y.trainer_years());
        assert_eq!(x.get::<i16>(OWN_STANDING), y.get::<i16>(OWN_STANDING));
    }

    /// The human managers' new season over the original's pair, SeasonEnd364
    /// settled first: the board's confidence five up to 88, the nerves back
    /// near a hundred, his club's cash noted, the season's marks and flags
    /// and his entries' flags at nought, as NewSeason000 keeps them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_opens_the_managers_year_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        settle_season(&mut ours, &crate::league::LeagueTables::load(&exe).unwrap());
        open_managers(&mut ours, &mut Random::new(3));
        let (x, y) = (&ours.managers[0], &theirs.managers[0]);
        assert_eq!(x.confidence(), y.confidence());
        assert!((96..=100).contains(&x.get::<i16>(NERVES)) && (96..=100).contains(&y.get::<i16>(NERVES)));
        assert_eq!(x.get::<i32>(CLUB_CASH), y.get::<i32>(CLUB_CASH), "the club's cash");
        for at in [MARKS_SUM, MARKS_COUNT, 0x1f0, 0x1a8] {
            assert_eq!(x.get::<u16>(at), y.get::<u16>(at), "manager +{at:#x}");
        }
        for k in 0..ENTRIES {
            let at = ENTRIES_AT + k * ENTRY;
            assert_eq!((x.get::<u8>(at), x.get::<u16>(at + 6)), (y.get::<u8>(at), y.get::<u16>(at + 6)), "entry {k}");
        }
    }

    /// From the original's NewSeason000 — its clubs in their new leagues
    /// and places, the UEFA cup's mark (set after) taken off — the respect
    /// every played club opens the season at comes out as the original's,
    /// the mood and the tactics within their draws, its worth at the
    /// season's start but at the four amateurs moved up, and its situation
    /// at every club.
    /// Past the first season each played club's board sets its goals
    /// right after its tactics, club by club in the leagues' order
    /// (`FUN_00772bee` from `FUN_00774088`: the draw in 3 at 0x773213,
    /// then the one in 102 at 0x773354), and they come out as
    /// [`crate::season::open_club_goals`] sets them from the same draw.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn each_clubs_goals_follow_its_tactics() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let read = || Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mut ours = read();
        crate::random::record(true);
        open_tactics(&mut ours, Some(&data.rules), &mut Random::new(5));
        let ranges: Vec<u32> = crate::random::recorded().iter().map(|d| d.range).collect();
        crate::random::record(false);
        // Each club's mood (in 41 at 0x7736aa) and draw in 100 (0x773a12)
        // follow its goals; then a computer club's shirts (in 40 at
        // 0x6d9812) and the search plan (in 5 at 0x6a08d2) before the
        // next club's cash (in 10 at 0x772d38) and tactics.
        assert_eq!(ranges[..4], [3, 102, 41, 100]);
        let next = 4 + ranges[4..].iter().position(|&r| r == 3).unwrap();
        assert!(next > 4 && ranges[4..next].iter().all(|&r| r == 5 || r == 40), "{:?}", &ranges[..next + 4]);
        assert_eq!(ranges[next..next + 4], [3, 102, 41, 100]);
        // The first club of the first league's list, opened alone from the
        // same generator, takes the same goals.
        let country = crate::opponent::played_nations(&ours)[0];
        let (number, _, _) = crate::first_season::opening_order(&ours, country)[0];
        let mut alone = read();
        let mut random = Random::new(5);
        random.below(3);
        crate::season::open_club_goals(&mut alone, &data.rules, (country, number), &mut random);
        let goals = |r: &Records| (r.team(country, number).unwrap().get::<u8>(0x135), r.team(country, number).unwrap().get::<u8>(0x136));
        assert_eq!(goals(&ours), goals(&alone));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_clubs_open_the_season_with_the_originals_respect() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("NewSeason000.an3"), read("NewSeason000.an3"));
        let played = crate::opponent::played_nations(&theirs);
        for &c in &played {
            for t in 0..ours.countries.team_count(usize::from(c)).max(0) as u16 {
                let team = ours.team_mut(c, t).unwrap();
                team.put::<u16>(SEASON_FLAGS, team.get::<u16>(SEASON_FLAGS) & !0x10);
                team.set_respect(-1);
            }
        }
        open_tactics(&mut ours, None, &mut Random::new(2));
        let (mut same, mut all, mut worth) = (0, 0, 0);
        for &c in &played {
            for t in 0..ours.countries.team_count(usize::from(c)).max(0) as u16 {
                let (x, y) = (ours.team(c, t).unwrap(), theirs.team(c, t).unwrap());
                all += 1;
                same += i32::from(x.respect() == y.respect());
                worth += i32::from(club::<i64>(x, SEASON_START_WORTH) == club::<i64>(y, SEASON_START_WORTH));
                // The tactics: one setting throughout, as the original's or
                // one off by the draw.
                let (mine, theirs) = (x.get::<u8>(TACTIC_BYTES[0]), y.get::<u8>(TACTIC_BYTES[0]));
                // (A club in no league had its place put to nought after.)
                assert!(y.level() == 10 || mine.abs_diff(theirs) <= 1, "{c}/{t}: {mine} {theirs}");
                let fields = (0..TACTIC_FIELDS).fold(0u16, |v, k| v | u16::from(mine) << (3 * k));
                assert_eq!((x.get::<u16>(TACTICS_AT) & TACTIC_BITS, x.get::<u8>(TACTIC_BYTES[1])), (fields, mine), "{c}/{t}");
                // The past seasons' bytes move on from where the original's
                // stand, the second taking the season's honours.
                let honours = u8::from(x.get::<u16>(SEASON_FLAGS) & HONOURS != 0);
                assert_eq!(x.get::<u8>(PAST_SEASONS[0]), y.get::<u8>(PAST_SEASONS[0]) << 2, "{c}/{t}");
                assert_eq!(x.get::<u8>(PAST_SEASONS[1]), y.get::<u8>(PAST_SEASONS[1]) << 1 | honours, "{c}/{t}");
                let mood = i32::from(x.mood());
                assert!((MOOD_BASE as i32 - 30..=MOOD_BASE as i32 + 40 + 50).contains(&mood), "{c}/{t}: mood {mood}");
            }
        }
        assert!(all > 200 && same == all, "{same} of {all}");
        // The worth at the season's start too, but at the amateurs moved up
        // whose cash the original sets after it.
        assert!(worth + 4 >= all, "worth {worth} of {all}");
        // The situation from the original's own bytes, as they stood when
        // it was set, comes out as the original's at every club.
        for &c in &played {
            for t in 0..theirs.countries.team_count(usize::from(c)).max(0) as u16 {
                let y = theirs.team(c, t).unwrap();
                let index = usize::try_from(theirs.countries.first_team(usize::from(c))).unwrap_or(0) + usize::from(t);
                let stadium = theirs.block(&format!("{STADIUMS}[{index}]")).and_then(|b| b.get(STADIUM_OWN).copied());
                assert_eq!(situation(y, stadium), y.get::<u8>(SITUATION_AT), "{c}/{t}");
            }
        }
    }

    /// From SeasonEnd364 the staff's contracts of two years and more run a
    /// year down as the original's NewSeason000 has them, their seasons at
    /// the club one more, and no other person's years move.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_staffs_contracts_run_down_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        close_staff(&mut ours, &mut Random::new(5));
        let mut moved = 0;
        for id in 1..usize::from(LAST_PERSON) {
            let (Some(x), Some(y), Some(z)) = (ours.persons.get(id), theirs.persons.get(id), before.persons.get(id)) else { continue };
            if x.get::<u8>(STAFF_YEARS) != z.get::<u8>(STAFF_YEARS) {
                moved += 1;
                assert_eq!(x.get::<u8>(STAFF_YEARS), y.get::<u8>(STAFF_YEARS), "person {id}'s years");
                assert_eq!(x.get::<u8>(STAFF_SEASONS), y.get::<u8>(STAFF_SEASONS), "person {id}'s seasons");
            }
        }
        assert!(moved > 250, "{moved}");
    }

    /// A staff man at his contract's last year: kept while his club met
    /// its goal, let go at once while his +0x4e is set — the
    /// manager-trainer taking the club's other two posts along — and,
    /// short of the goal by three places, nine times in ten.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_staffs_last_years_end_by_the_clubs_season() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        // Every shirt given up, so that the crowded positions draw theirs.
        let read = || {
            let mut records = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
            for player in &mut records.players {
                player.put::<u8>(0x223, 0);
            }
            records
        };
        let before = read();
        let country = crate::opponent::played_nations(&before)[0];
        let number = 0;
        let staff = [1000, 1001, 1002];
        let set = |r: &mut Records, verdict: i8, going: u8| {
            let team = r.team_mut(country, number).unwrap();
            team.put::<i8>(STAFF_VERDICT, verdict);
            team.set_staff(staff);
            for id in staff {
                let p = &mut r.persons[usize::from(id)];
                p.put::<u8>(STAFF_YEARS, 1);
                p.put::<u8>(STAFF_GOING, going);
            }
        };
        let mut kept = read();
        set(&mut kept, 2, 0);
        close_staff(&mut kept, &mut Random::new(1));
        assert_eq!(kept.team(country, number).unwrap().staff(), staff, "met its goal");
        let mut gone = read();
        set(&mut gone, 0, 1);
        close_staff(&mut gone, &mut Random::new(1));
        assert_eq!(gone.team(country, number).unwrap().staff(), [0; 3], "the manager-trainer takes all");
        assert_eq!(gone.persons[usize::from(staff[0])].get::<u8>(STAFF_YEARS), 0);
        assert_eq!(gone.block(&format!("0xbe3920[{}]", staff[0])).unwrap()[STAFF_YEARS - 0x20], 0, "saved");
        assert_eq!(gone.persons[usize::from(staff[1])].get::<u8>(STAFF_YEARS), 1, "the others' records stand");
        let mut lost = 0;
        for seed in 0..200 {
            let mut r = read();
            set(&mut r, -5, 0);
            close_staff(&mut r, &mut Random::new(seed));
            if r.team(country, number).unwrap().staff()[0] == 0 {
                lost += 1;
            }
        }
        assert!((165..=195).contains(&lost), "{lost} of 200");
    }

    /// The new season's managers' year leaves the humans' last-match
    /// statistics empty, as the original's NewSeason000 has them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_last_matchs_statistics_go_with_the_season() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let name = format!("{LAST_MATCH}[0]");
        assert!(ours.block(&name).unwrap().iter().any(|&b| b != 0));
        open_managers(&mut ours, &mut Random::new(1));
        for slot in 0..LAST_MATCH_SLOTS {
            let name = format!("{LAST_MATCH}[{slot}]");
            assert_eq!(ours.block(&name), theirs.block(&name), "{name}");
        }
    }

    /// The objects the new season clears, over the original's pair: the
    /// eleven of the year, the talks booked, the appointments and the
    /// others stand as NewSeason000 keeps them, and so do the tables of the
    /// countries kept in short, their country numbers only (`0x1c4be78`,
    /// which the original fills again, aside).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_clears_its_objects_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        clear_objects(&mut ours);
        for name in CLEARED_OBJECTS.into_iter().filter(|&n| n != "0x1c4be78" && n != "0x1c65e88").chain([KEPT_TABLES]) {
            assert_eq!(ours.block(name), theirs.block(name), "{name}");
        }
    }

    /// The new season opens the saved one — measured on the original's
    /// pair, its last day before the season end (SeasonEnd364) against
    /// its first day after (NewSeason000). The counters and the calendar
    /// roll as above, every league of the four countries played stands
    /// with no matchday played, no result written and no crowd kept, and
    /// the cups stand set up as the original's with their first round
    /// drawn and nothing played ([`crate::cup_draw`]). The original's own
    /// lottery figure (995) stands in place of the replica's drawn one.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_opens_the_saved_season() {
        use crate::opponent::{self, HIGHEST_PAIRING, League, PAIRING, PAIRINGS};
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut closed, opened) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        open_season(&mut closed, &mut Random::new(7));
        let (a, b) = (&closed.globals, &opened.globals);
        assert_eq!((a.seasons(), a.start_year()), (b.seasons(), b.start_year()));
        assert_eq!((a.day(), a.week_start(), a.half_weeks()), (0, 0, 0));
        assert_eq!(
            (a.first_day(), a.date(), a.day_of_year(), a.year_days()),
            (b.first_day(), b.date(), b.day_of_year(), b.year_days())
        );
        assert_eq!((a.europe_stage(), a.uefa_round()), (b.europe_stage(), b.uefa_round()));
        assert_eq!(b.lottery(), 995, "the original's drawn lottery");
        assert!(a.lottery() < 1000, "the replica draws one of its own");
        for at in (0xb5dfb0..0xb5dfba).chain([0xb5dfc4, 0xb5dfc5, 0xb5d1a4, 0xb5d1a5]) {
            assert_eq!(a.get::<u8>(at), b.get::<u8>(at), "globals {at:#x}");
        }
        for at in [0xb5cca0, 0xb5cca2] {
            assert_eq!(a.get::<u16>(at), b.get::<u16>(at), "today's pair, globals {at:#x}");
        }
        let (x, y) = (
            closed.block(crate::world_day::DAY_TABLE).unwrap(),
            opened.block(crate::world_day::DAY_TABLE).unwrap(),
        );
        assert_eq!(x[..0x14], y[..0x14], "the ten coming years' day offsets");
        assert_eq!(
            x[0x14..0x14 + 2000 * 4],
            y[0x14..0x14 + 2000 * 4],
            "the 2000 day pairs"
        );
        for nation in opponent::played_nations(&closed) {
            for level in 0..closed.countries.leagues(usize::from(nation)).max(0) {
                let (x, y) = (
                    League::of(&closed, nation, level as u8).unwrap(),
                    League::of(&opened, nation, level as u8).unwrap(),
                );
                assert_eq!((x.played(), y.played()), (0, 0), "{nation} league {level} played");
                for day in 0..x.matchdays() {
                    assert!(x.games(day).iter().all(|g| g.2.is_none()), "{nation} {level} +{day}");
                    assert!(y.games(day).iter().all(|g| g.2.is_none()), "{nation} {level} kept");
                }
                assert!(x.matchday_crowds().iter().all(|c| *c == 0), "{nation} {level} crowds");
                assert!(y.matchday_crowds().iter().all(|c| *c == 0), "{nation} {level} kept");
            }
            let slot = closed.countries.slot(usize::from(nation));
            let name = format!("{:#x}[{slot}]", opponent::CUPS_AT);
            let (Some(cup), Some(kept)) = (closed.block(&name), opened.block(&name)) else {
                continue;
            };
            assert_eq!(cup[..0xc], kept[..0xc], "country {nation}'s cup setup");
            for q in 0..=HIGHEST_PAIRING {
                let at = PAIRINGS + q * PAIRING;
                let drawn = |c: &[u8]| c[at] != 0;
                assert_eq!(drawn(cup), drawn(kept), "{nation} pairing {q} drawn");
                assert!(cup[at + 8..at + PAIRING].iter().all(|&x| x == 0), "{nation} pairing {q} unplayed");
            }
        }
    }

    /// The contracts count down a year at the new season and a moved club
    /// loses them all, measured on the human club of the pair — its boards'
    /// package and its television's run out from one year to none as the
    /// original's do (the main sponsor the original then fills again with
    /// its fallback contract, not built) — and on two clubs set up here;
    /// each moved club of a human with a sponsor posts its dissolution to
    /// the trainer byte, as the original's message 0x10c does.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_contracts_count_down_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        for i in 0..ours.teams.len() {
            let flags = theirs.teams[i].get::<u16>(SEASON_FLAGS) & MOVED;
            let team = &mut ours.teams[i];
            team.put::<u16>(SEASON_FLAGS, team.get::<u16>(SEASON_FLAGS) & !MOVED | flags);
        }
        let slot = ours.human_slot(0).unwrap();
        let (c, t) = (ours.managers[slot].country() as u16, ours.managers[slot].team() as u16);
        let before = CONTRACT_YEARS.map(|at| club::<u8>(ours.team(c, t).unwrap(), at));
        // The dissolved posts (message 0x10c) the copied moves call for:
        // each moved club of a human with a sponsor, to its trainer byte.
        let mut posts = Vec::new();
        for i in 0..ours.teams.len() {
            let team = &ours.teams[i];
            let country = i16::from(team.country());
            let humans = team.humans();
            if country != 0
                && ours.globals.played(country)
                && team.get::<u16>(SEASON_FLAGS) & MOVED != 0
                && club::<u16>(team, SPONSOR_NUMBER) > 0
                && (humans[0] != 0 || humans[1] != 0)
            {
                posts.push(SponsorEnded { manager: humans[0] });
            }
        }
        let told = count_down_contracts(&mut ours);
        assert_eq!(told, posts, "the moved clubs' dissolution posts");
        let (x, y) = (ours.team(c, t).unwrap(), theirs.team(c, t).unwrap());
        for (k, &at) in CONTRACT_YEARS.iter().enumerate().skip(1) {
            assert_eq!(club::<u8>(x, at), club::<u8>(y, at), "{c}/{t} +{at:#x} was {}", before[k]);
        }
        assert_eq!(club::<u8>(x, CONTRACT_YEARS[0]), before[0].saturating_sub(1));
        assert!(before[1..].iter().any(|&v| v > 0), "a contract to count down");
        for i in 0..ours.teams.len() {
            for k in 0..BOARDS {
                let at = BOARD_YEARS + k * BOARD_STRIDE;
                assert_eq!(club::<u8>(&ours.teams[i], at), club::<u8>(&theirs.teams[i], at), "{i} board {k}");
            }
        }
        // A club staying counts down, one moved loses all.
        let i = ours.team_index(c, t).unwrap();
        for flag in [0u16, 4] {
            let mut team = ours.teams[i].clone();
            team.put::<u16>(SEASON_FLAGS, team.get::<u16>(SEASON_FLAGS) & !MOVED | flag);
            put::<u8>(&mut team, 0x509, 3);
            put::<u8>(&mut team, 0x5a1, 0);
            put::<u8>(&mut team, BOARD_YEARS + 5 * BOARD_STRIDE, 2);
            put::<u16>(&mut team, SPONSOR_NUMBER, 7);
            ours.teams[i] = team;
            let human = ours.teams[i].humans()[0];
            let told = count_down_contracts(&mut ours);
            let team = &ours.teams[i];
            let years = if flag == 0 { [2, 0, 1] } else { [0, 0, 0] };
            assert_eq!(
                [club::<u8>(team, 0x509), club::<u8>(team, 0x5a1), club::<u8>(team, BOARD_YEARS + 5 * BOARD_STRIDE)],
                years,
                "flag {flag}"
            );
            // A moved club with a sponsor of a human posts its dissolution
            // to the trainer byte.
            assert_eq!(
                told.contains(&SponsorEnded { manager: human }),
                flag != 0 && human != 0,
                "flag {flag} post to {human}"
            );
        }
    }

    /// The planned clubs' new-season fields come out as the original's:
    /// on its first new-season day every club below the tenth level but
    /// the human's, with the fields put to nought, is planned back to the
    /// original's values from its league, place and class; the human's and
    /// the amateurs' stay as they were.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_planned_clubs_open_the_season_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("NewSeason000.an3"), read("NewSeason000.an3"));
        let words = [0x19c, 0x1a0, 0x1b0, 0x1b8, 0x12c, 0x130, 0x1b4, 0x2bc, 0x26c, 0x270, 0x274, 0x278, 0x194, 0x29c, 0x280, 0x17c, 0x504];
        let bytes = [0x5e0, 0x5e1, 0x5e2, 0x1f8, 0x300, 0x301, 0x302, 0x303];
        for team in ours.teams.iter_mut() {
            for at in words {
                put::<i32>(team, at, 0);
            }
            for at in bytes {
                put::<u8>(team, at, 0);
            }
            put::<u16>(team, 0x5c4, 0);
            put::<u16>(team, 0x1fc, 0);
        }
        let (mut count, mut kept) = (0, 0);
        for i in 0..ours.teams.len() {
            let country = i16::from(ours.teams[i].country());
            if country == 0 || !ours.globals.played(country) {
                continue;
            }
            let holders = theirs.block(HOLDERS).unwrap().to_vec();
            let first = theirs.countries.first_team(usize::from(ours.teams[i].country())) as usize;
            let held = holder(&holders, ours.teams[i].country(), i - first);
            if planned(&ours.teams[i]) {
                for id in ours.teams[i].players() {
                    if let Some(p) = ours.players.get_mut(usize::from(id)).filter(|_| id != 0) {
                        p.put::<i16>(EXTRA_INSURANCE, -1);
                    }
                }
                insure_squad(&mut ours, i);
                for id in ours.teams[i].players().into_iter().filter(|&id| id != 0) {
                    let (x, y) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                    assert_eq!(x.get::<i16>(EXTRA_INSURANCE), y.get::<i16>(EXTRA_INSURANCE), "{i} player {id}");
                }
            }
            let cover = insurance(&ours, &ours.teams[i]);
            plan_season(&mut ours.teams[i], true, held, cover);
            let (x, y) = (&ours.teams[i], &theirs.teams[i]);
            if y.humans()[1] != 0 || y.level() >= 10 {
                assert_eq!(club::<i32>(x, 0x19c), 0, "{i} not planned");
                kept += 1;
                continue;
            }
            for at in words {
                assert_eq!(club::<i32>(x, at), club::<i32>(y, at), "{i} +{at:#x}");
            }
            for at in bytes {
                assert_eq!(club::<u8>(x, at), club::<u8>(y, at), "{i} +{at:#x}");
            }
            assert_eq!(club::<u16>(x, 0x5c4), club::<u16>(y, 0x5c4), "{i} +0x5c4");
            assert_eq!(club::<u16>(x, 0x1fc), club::<u16>(y, 0x1fc), "{i} +0x1fc");
            count += 1;
        }
        assert!(count > 140 && kept > 0, "{count} planned, {kept} kept");
    }

    /// The staff's salaries for the season come out as the original's on
    /// its first new-season day: every computer club's trainer at +0x158, its
    /// manager-trainer or manager at +0x154, its co-trainer at +0x15c and
    /// its one more at +0x160 — the whole year's in July —, and the grade's
    /// sum at +0x1ac by the grade the season's end left.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_staffs_salaries_are_planned_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("NewSeason000.an3"), read("NewSeason000.an3"));
        assert_eq!(ours.globals.get::<i16>(MONTH_AT), 7, "July");
        let mut count = 0;
        for i in 0..ours.teams.len() {
            let country = i16::from(ours.teams[i].country());
            if country == 0 || !ours.globals.played(country) || ours.teams[i].humans() != [0, 0] {
                continue;
            }
            for at in [0x154, 0x158, 0x15c, 0x160] {
                put::<i32>(&mut ours.teams[i], at, -1);
            }
            plan_staff(&mut ours, i);
            for at in [0x154, 0x158, 0x15c, 0x160] {
                assert_eq!(club::<i32>(&ours.teams[i], at), club::<i32>(&theirs.teams[i], at), "{i} +{at:#x}");
            }
            count += 1;
        }
        assert!(count > 200, "{count}");
        // The grade's sum by the grade held at the season's end.
        let mut old = read("SeasonEnd364.an3");
        for i in 0..old.teams.len() {
            let country = i16::from(old.teams[i].country());
            if country == 0 || !old.globals.played(country) || old.teams[i].humans() != [0, 0] {
                continue;
            }
            plan_staff(&mut old, i);
            assert_eq!(club::<i32>(&old.teams[i], 0x1ac), club::<i32>(&theirs.teams[i], 0x1ac), "{i} +0x1ac");
        }
    }

    /// The walk's drawn sums come out as one of the original's draws: on
    /// its first new-season day every planned club's +0x18c, +0x1a8,
    /// +0x1a4, their copies, +0x4fc and +0x500 are reproduced by some draw.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_drawn_sums_are_one_of_the_originals_draws() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let theirs = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let fields = [0x18c, 0x1a8, 0x1a4, 0x294, 0x2b0, 0x2ac, 0x500];
        let (mut count, mut shared) = (0, 0);
        for i in 0..theirs.teams.len() {
            let country = i16::from(theirs.teams[i].country());
            if country == 0 || !theirs.globals.played(country) || !planned(&theirs.teams[i]) {
                continue;
            }
            let skill = manager_skill(&theirs, &theirs.teams[i]);
            let want = fields.map(|at| club::<i32>(&theirs.teams[i], at));
            let fifths = club::<u16>(&theirs.teams[i], 0x4fc);
            let found = (0..200).any(|seed| {
                let mut team = theirs.teams[i].clone();
                let mut random = Random::new(seed);
                let tenths = random.below(2) as i32 + 7;
                let more = random.below(2) as i32;
                plan_drawn(&mut team, skill, tenths, more);
                plan_rest_drawn(&mut team, &mut random);
                fields.map(|at| club::<i32>(&team, at)) == want && club::<u16>(&team, 0x4fc) == fifths
            });
            assert!(found, "{i}: {want:?}");
            count += 1;
            shared += i32::from(want[0] == 0);
        }
        assert!(count > 140 && shared > 0, "{count} planned, {shared} sharing");
    }

    /// The European television's offer is one of the original's draws:
    /// on its first new-season day every planned club's +0x5e8, +0x5ec
    /// and +0x5f0 are reproduced by a draw (`FUN_005b9a2a`), and they
    /// stand apart from the clearing's two millions.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_european_tv_offer_is_one_of_the_originals_draws() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let theirs = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mut count = 0;
        for i in 0..theirs.teams.len() {
            let country = i16::from(theirs.teams[i].country());
            if country == 0 || !theirs.globals.played(country) || !planned(&theirs.teams[i]) {
                continue;
            }
            let team = &theirs.teams[i];
            let want = (club::<i32>(team, 0x5e8), club::<i32>(team, 0x5ec), club::<u8>(team, 0x5f0));
            assert_ne!(want.0, 2_000_000, "{i}");
            let found = (0..200).any(|seed| {
                let mut ours = team.clone();
                draw_european_tv(&mut ours, &mut Random::new(seed));
                (club::<i32>(&ours, 0x5e8), club::<i32>(&ours, 0x5ec), club::<u8>(&ours, 0x5f0)) == want
            });
            assert!(found, "{i}: {want:?}");
            count += 1;
        }
        assert!(count > 140, "{count} planned");
    }

    /// The main sponsor's number is one of the original's draws: on its
    /// first new-season day every planned club's +0x4ea is reproduced by a
    /// draw among its cup system's forty, its +0x4ec by a draw over the
    /// plan's figure, its boards' package by a draw of its row, its
    /// television contract by a draw of its league's and its shirt's —
    /// signed anew where the countdown left none, else kept a year shorter.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_sponsors_number_is_one_of_the_originals_draws() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let theirs = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let old = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let (mut count, mut signed, mut kept) = (0, 0, 0);
        for i in 0..theirs.teams.len() {
            let country = i16::from(theirs.teams[i].country());
            if country == 0 || !theirs.globals.played(country) || !planned(&theirs.teams[i]) {
                continue;
            }
            let system = usize::from(theirs.countries.cup_system(usize::from(theirs.teams[i].country())));
            let want = club::<u16>(&theirs.teams[i], 0x4ea);
            let found = (0..400).any(|seed| {
                let mut team = theirs.teams[i].clone();
                number_sponsor(&mut team, system, &mut Random::new(seed));
                club::<u16>(&team, 0x4ea) == want
            });
            assert!(found, "{i}: {want} of system {system}");
            let figure = club::<i32>(&theirs.teams[i], 0x4ec);
            let found = (0..400).any(|seed| {
                let mut team = theirs.teams[i].clone();
                plan_price(&mut team, system, &mut Random::new(seed));
                club::<i32>(&team, 0x4ec) == figure
            });
            assert!(found, "{i}: +0x4ec {figure}, base {}", price_base(&theirs.teams[i], system));
            let boards = [0x5a4, 0x1f0, 0x2f8].map(|at| club::<i32>(&theirs.teams[i], at));
            let bytes = [0x5a0, 0x5a1].map(|at| club::<u8>(&theirs.teams[i], at));
            let found = (0..400).any(|seed| {
                let mut team = theirs.teams[i].clone();
                sign_boards(&mut team, system, &mut Random::new(seed));
                [0x5a4, 0x1f0, 0x2f8].map(|at| club::<i32>(&team, at)) == boards
                    && [0x5a0, 0x5a1].map(|at| club::<u8>(&team, at)) == bytes
            });
            assert!(found, "{i}: boards {boards:?} {bytes:?}");
            let tv = [0x5b4, 0x1f4, 0x2fc].map(|at| club::<i32>(&theirs.teams[i], at));
            let tv_bytes = [0x5b0, 0x5b1].map(|at| club::<u8>(&theirs.teams[i], at));
            let found = (0..4000).any(|seed| {
                let mut team = theirs.teams[i].clone();
                sign_television(&mut team, system, true, &mut Random::new(seed));
                [0x5b4, 0x1f4, 0x2fc].map(|at| club::<i32>(&team, at)) == tv
                    && [0x5b0, 0x5b1].map(|at| club::<u8>(&team, at)) == tv_bytes
            });
            assert!(found, "{i}: television {tv:?} {tv_bytes:?}");
            // The shirt: a club the countdown left none signs anew, one
            // with years left keeps its contract a year shorter.
            let was = |at: usize| club::<u8>(&old.teams[i], at);
            let moved = theirs.teams[i].get::<u16>(SEASON_FLAGS) & MOVED != 0;
            let shirt = [0x5ac, 0x204, 0x30c].map(|at| club::<i32>(&theirs.teams[i], at));
            let shirt_bytes = [0x5a8, 0x5a9].map(|at| club::<u8>(&theirs.teams[i], at));
            if moved || was(0x5a9) <= 1 {
                let found = (0..4000).any(|seed| {
                    let mut team = theirs.teams[i].clone();
                    put::<u8>(&mut team, 0x5a9, 0);
                    sign_shirt(&mut team, system, true, &mut Random::new(seed));
                    [0x5ac, 0x204, 0x30c].map(|at| club::<i32>(&team, at)) == shirt
                        && [0x5a8, 0x5a9].map(|at| club::<u8>(&team, at)) == shirt_bytes
                });
                assert!(found, "{i}: shirt {shirt:?} {shirt_bytes:?}");
                signed += 1;
            } else {
                assert_eq!(shirt_bytes[1], was(0x5a9) - 1, "{i} shirt's years");
                assert_eq!(shirt, [club::<i32>(&old.teams[i], 0x5ac); 3], "{i} shirt kept");
                kept += 1;
            }
            count += 1;
        }
        assert!(count > 140 && signed > 0 && kept > 0, "{count}: {signed} shirts signed, {kept} kept");
    }

    /// The new season's shirt numbers: from the season-end save every
    /// club's players come out with a number, and the
    /// original's turn agrees for every player it numbers the same club
    /// and position by, where no draw was needed.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_shirts_are_numbered_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let before: Vec<u8> = ours.players.iter().map(|p| p.get::<u8>(0x223)).collect();
        number_shirts(&mut ours, &mut Random::new(5));
        let (mut kept, mut same) = (0, 0);
        for i in 0..ours.teams.len() {
            let country = i16::from(ours.teams[i].country());
            if country == 0 || !ours.globals.played(country) {
                continue;
            }
            let squad: Vec<usize> = ours.teams[i].players().into_iter().filter(|&id| id != 0).map(usize::from).collect();
            for &id in &squad {
                let n = ours.players[id].get::<u8>(0x223);
                // (A number held further down the order is marked only when
                // the order reaches it, so the original may hand it out
                // twice; every player has one.)
                assert!(n != 0, "team {i} player {id}");
                // A player whose number stood alone keeps it, here as there
                // when the original kept him at the club.
                let alone = before[id] != 0 && squad.iter().filter(|&&o| before[o] == before[id]).count() == 1;
                if alone && theirs.teams[i].players().contains(&(id as u16)) {
                    kept += 1;
                    assert_eq!(n, before[id], "team {i} player {id}");
                    same += i32::from(theirs.players[id].get::<u8>(0x223) == n);
                }
            }
        }
        assert!(kept > 1000 && same * 100 >= kept * 95, "{same} of {kept} kept as the original");
    }

    /// The season tickets' target comes out as the original's: on its
    /// first new-season day every planned club's +0x124 is what its
    /// league, prices, rank, flags and stadium give.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_tickets_are_targeted_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let theirs = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mut count = 0;
        for i in 0..theirs.teams.len() {
            let team = &theirs.teams[i];
            let country = i16::from(team.country());
            if country == 0 || !theirs.globals.played(country) || !planned(team) {
                continue;
            }
            let system = usize::from(theirs.countries.cup_system(usize::from(team.country())));
            let capacity = theirs
                .block(&format!("{STADIUMS}[{i}]"))
                .and_then(|b| b.get(STADIUM_CAPACITY..STADIUM_CAPACITY + 4))
                .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            assert_eq!(ticket_target(&theirs, team, system, capacity), club::<i32>(team, SEASON_TICKETS), "{i} season tickets");
            count += 1;
        }
        assert!(count > 100, "{count} planned clubs");
    }

    /// The team bonuses come out as the original's: on its first
    /// new-season day every computer club, the fields put to nought, is
    /// planned back to its rows and bonuses, and its season's expected
    /// bonuses with them; an amateur club its players' pay carried on and
    /// its stadium sum by one of its draws.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_team_bonuses_are_planned_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let theirs = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let last = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let mut count = 0;
        for i in 0..theirs.teams.len() {
            let country = i16::from(theirs.teams[i].country());
            if country == 0 || !theirs.globals.played(country) || theirs.teams[i].humans()[1] != 0 {
                continue;
            }
            let system = usize::from(theirs.countries.cup_system(usize::from(theirs.teams[i].country())));
            let mut team = theirs.teams[i].clone();
            for k in 0..5 {
                put::<u16>(&mut team, BONUS_ROWS_AT + 2 * k, 0);
            }
            for at in [TITLE_BONUS, EUROPE_BONUS, PROMOTED_BONUS, LAST_BONUS] {
                put::<i32>(&mut team, at, -1);
            }
            if team.level() >= 10 {
                assert_eq!(players_carried_on(&theirs, &team), club::<i32>(&theirs.teams[i], 0x17c), "{i} players carried on");
                let skill = manager_skill(&theirs, &team);
                let want = club::<i32>(&theirs.teams[i], 0x1b0);
                let found = (0..400).any(|seed| {
                    let mut t = team.clone();
                    clear_stadium(&mut t, true, skill, &mut Random::new(seed));
                    club::<i32>(&t, 0x1b0) == want
                });
                assert!(found, "{i}: amateur stadium {want}, skill {skill}");
                let want = club::<i32>(&theirs.teams[i], 0x1a4);
                let found = (0..40).any(|seed| {
                    let mut t = team.clone();
                    clear_drawn(&mut t, skill, &mut Random::new(seed));
                    club::<i32>(&t, 0x1a4) == want
                });
                assert!(found, "{i}: amateur drawn {want}, skill {skill}");
            }
            plan_bonuses(&mut team, system);
            // The expected bonuses by the +0x5c4 the season's end left.
            let old = club::<u16>(&last.teams[i], 0x5c4);
            put::<u16>(&mut team, 0x5c4, old);
            assert_eq!(expected_bonuses(&theirs, &team), club::<i32>(&theirs.teams[i], EXPECTED_BONUSES), "{i} expected bonuses");
            for k in 0..5 {
                let at = BONUS_ROWS_AT + 2 * k;
                assert_eq!(club::<u16>(&team, at), club::<u16>(&theirs.teams[i], at), "{i} +{at:#x}");
            }
            for at in [TITLE_BONUS, EUROPE_BONUS, PROMOTED_BONUS, LAST_BONUS] {
                assert_eq!(club::<i32>(&team, at), club::<i32>(&theirs.teams[i], at), "{i} +{at:#x}");
            }
            count += 1;
        }
        assert!(count > 200, "{count}");
    }

    /// The main sponsor's offer is among the original's draws: on its
    /// first new-season day every planned club's years, cut, sums and
    /// attendance contract each come out of some draw of the offer.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_main_sponsors_offer_is_among_the_originals_draws() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let theirs = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let holders = theirs.block(HOLDERS).unwrap().to_vec();
        let words: Vec<usize> = (0..8).map(|k| 0x510 + k * 4).chain([0x2f4, 0x1ec]).collect();
        let mut count = 0;
        for i in 0..theirs.teams.len() {
            let country = i16::from(theirs.teams[i].country());
            if country == 0 || !theirs.globals.played(country) || !planned(&theirs.teams[i]) {
                continue;
            }
            let t = &theirs.teams[i];
            let system = usize::from(theirs.countries.cup_system(usize::from(t.country())));
            let first = theirs.countries.first_team(usize::from(t.country())) as usize;
            let held = holder(&holders, t.country(), i - first);
            let skill = manager_skill(&theirs, t);
            let b = theirs.block(&format!("{STADIUMS}[{i}]")).unwrap();
            let capacity = i32::from_le_bytes(b[STADIUM_CAPACITY..STADIUM_CAPACITY + 4].try_into().unwrap());
            let mut seen_words: Vec<std::collections::HashSet<i32>> = vec![Default::default(); words.len()];
            let mut seen_bytes: [std::collections::HashSet<u8>; 2] = Default::default();
            for seed in 0..4000 {
                let mut team = t.clone();
                sign_main_sponsor(&mut team, system, skill, held, capacity, true, &mut Random::new(seed));
                for (k, &at) in words.iter().enumerate() {
                    seen_words[k].insert(club::<i32>(&team, at));
                }
                seen_bytes[0].insert(club::<u8>(&team, 0x509));
                seen_bytes[1].insert(club::<u8>(&team, 0x50a));
            }
            for (k, &at) in words.iter().enumerate() {
                let want = club::<i32>(t, at);
                assert!(seen_words[k].contains(&want), "{i} +{at:#x}: {want} not among {:?}", seen_words[k].iter().take(8).collect::<Vec<_>>());
            }
            assert!(seen_bytes[0].contains(&club::<u8>(t, 0x509)), "{i} years {}", club::<u8>(t, 0x509));
            assert!(seen_bytes[1].contains(&club::<u8>(t, 0x50a)), "{i} cut {}", club::<u8>(t, 0x50a));
            count += 1;
        }
        assert!(count > 140, "{count}");
    }

    /// The played countries' clubs walked once more over the original's
    /// turn (SeasonEnd364 rolled over by the replica against NewSeason000,
    /// `FUN_00774a99`): every loan's end as the original's, and on both
    /// sides each club's youth classed by its own support — the bytes 3 to
    /// 8 of its stages 1, 2 or 3, the played bytes nought — and each
    /// reserve team's other income its first team's +0x18c (Germany 85's
    /// twice, as the walk's plan rest booked it already).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_walks_the_played_clubs_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let mut random = Random::new(5);
        let drawn = crate::promotion::draw(&mut ours, &mut random);
        crate::statistics::archive_leagues(&mut ours);
        crate::promotion::take(&mut ours, &drawn);
        open_season(&mut ours, &mut random);
        const STAGES: usize = 0xb7eeea - 0xb77500 - 0x20;
        let stages = |r: &Records, country: u16, n: usize| -> Vec<u8> {
            let slot = r.countries.slot(country.into());
            r.block(&format!("0xb77500[{slot}]")).unwrap()[STAGES + n * 0xc..STAGES + n * 0xc + 0xc].to_vec()
        };
        let (mut loans, mut classed, mut reserves) = (0, 0, 0);
        for country in crate::opponent::played_nations(&theirs) {
            let clubs = theirs.countries.team_count(usize::from(country));
            for n in 0..clubs as u16 {
                let (a, b) = (ours.team(country, n).unwrap(), theirs.team(country, n).unwrap());
                for k in 0..LOAN_SLOTS {
                    let at = LOANS_AT + k * LOAN_STRIDE;
                    if club::<u8>(b, at + LOAN_FLAGS) & LOAN_IN_USE != 0 {
                        assert_eq!(club::<i16>(a, at + LOAN_END), club::<i16>(b, at + LOAN_END), "{country}/{n} loan {k}");
                        loans += 1;
                    }
                }
                for (r, t, side) in [(&ours, a, "ours"), (&theirs, b, "theirs")] {
                    let support = club::<i32>(t, YOUTH_SUPPORT);
                    let class = if support > YOUTH_RICH { 1 } else if support < YOUTH_POOR { 3 } else { 2 };
                    let s = stages(r, country, usize::from(n));
                    assert_eq!(s[3..], [class, class, class, class, class, class, 0, 0, 0], "{side} {country}/{n} youth");
                    let reserve = t.linked()[1];
                    if reserve >= 0 && i16::from(reserve) < clubs {
                        let income = club::<i32>(r.team(country, reserve as u16).unwrap(), OTHER_INCOME);
                        if income == club::<i32>(t, OWN_STADIUM_MONEY) {
                            reserves += 1;
                        } else {
                            // Germany 85 pays its reserve 45 twice over:
                            // the walk's plan rest books it after 45 was
                            // cleared, this walk again.
                            assert_eq!((country, n), (14, 85), "{side} {country}/{n}'s reserve");
                        }
                    }
                }
                classed += 1;
            }
        }
        assert!(classed > 200 && reserves == 8, "{loans} loans, {classed} clubs, {reserves} reserves");
    }

    /// The season's settlement over the original's pair, the chain fed by
    /// the original's own generator: from the state the SeasonEnd364 save
    /// keeps (0x89dcc0, 0x89dcc4) the season end's steps run in the
    /// cycle's order — the risers' draw, the development, the retirements,
    /// the countries' places twice (the flags' pass and the entry's), the
    /// free agents, the deals, the clubs' close and the placements — and
    /// draw what the original draws, so every club of the countries played
    /// pays its bonuses on the original's squad and reads the same newest
    /// result as NewSeason000.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_settles_every_club_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let (Ok(closed), Ok(opened)) =
            (Save::read(&keeps.join("SeasonEnd364.an3")), Save::read(&keeps.join("NewSeason000.an3")))
        else {
            eprintln!("no SeasonEnd364 and NewSeason000 among the saves kept");
            return;
        };
        let word = |save: &Save, name: &str| {
            i64::from(i32::from_le_bytes(save.block(name).unwrap().data[..4].try_into().unwrap()))
        };
        let mut random = Random::from_state(word(&closed, "0x89dcc0"), word(&closed, "0x89dcc4"));
        let (mut ours, theirs) = (Records::from_save(closed).unwrap(), Records::from_save(opened).unwrap());
        let data = crate::data::Data::load(&dir).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let tables = LeagueTables::load(&exe).unwrap();
        let _drawn = crate::promotion::draw(&mut ours, &mut random);
        crate::promotion::count(&mut ours);
        crate::statistics::archive_strengths(&mut ours);
        crate::development::develop_played(&mut ours, false, &mut random);
        crate::rollover::retire_announced(&mut ours, &mut random);
        crate::statistics::archive_leagues(&mut ours);
        crate::statistics::fold_eternal(&mut ours);
        crate::europe_entry::give_places(&mut ours, &mut random);
        crate::promotion::flag(&mut ours, &data.rules.forecast.tickets);
        crate::europe_entry::qualify(&mut ours, &mut random);
        crate::rollover::count_first_seasons(&mut ours);
        let mut agents = crate::free_agents::release(&mut ours, &mut random);
        crate::deals::execute_with(&mut ours, &mut random, &mut agents);
        crate::season::close_goals(&mut ours, &data.rules);
        crate::rollover::close_played(&mut ours, &mut random);
        crate::rollover::close_kept(&mut ours, &mut random);
        crate::free_agents::place(&mut ours, &agents, (&data.rules.contract, &data.rules.value), &mut random);
        settle_season(&mut ours, &tables);
        let (mut same, mut all) = (0, 0);
        for country in crate::opponent::played_nations(&ours) {
            for n in 0..ours.countries.team_count(usize::from(country)).max(0) as u16 {
                let (a, b) = (ours.team(country, n).unwrap(), theirs.team(country, n).unwrap());
                all += 1;
                if a.get::<i64>(PAST_RESULTS[0]) == b.get::<i64>(PAST_RESULTS[0]) {
                    same += 1;
                } else {
                    eprintln!("{country}/{n}: ours {}, theirs {}", a.get::<i64>(PAST_RESULTS[0]), b.get::<i64>(PAST_RESULTS[0]));
                }
            }
        }
        assert_eq!((same, all), (212, 212), "the season's newest results");
    }
}

#[cfg(test)]
mod new_game {
    use super::*;

    /// The oracle's new game at its first turn (`runs/new-game/first-turn.an3`).
    fn first_turn() -> Option<Records> {
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle dump of a new game's first turn among the saves: ANSTOSS3_ORACLE is not set");
            return None;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/new-game/first-turn.an3");
        if !path.exists() {
            eprintln!("no oracle dump of a new game's first turn among the saves");
            return None;
        }
        Some(Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap())
    }

    /// The draws from `from` to `to`, none past `most`.
    fn draws(from: &Random, to: &Random, most: usize) -> Option<usize> {
        let mut count = from.clone();
        (0..most).position(|_| {
            if &count == to {
                return true;
            }
            count.below(2);
            false
        })
    }

    /// A new game's staff markets and pre-season Turniere as the
    /// original's (`FUN_007719a6` in the calculation, the oracle's new
    /// game, its first-turn dump). The dump stands after it, so the test
    /// first takes back what it wrote: the human club's co-trainer and
    /// goalkeeper trainer (+0xa2, +0xa4) unhired, their contracts at
    /// none; the goalkeeper trainers' asked years at none, as no walk
    /// asked them before (the co-trainers' `FUN_00409a3f` had, in
    /// `FUN_0065e659`); no club hosting a Turnier. From the generator as
    /// the original's stood (trace index 775751), the co-trainers' market
    /// made anew takes 31 newcomers by draws of 60, every goalkeeper
    /// trainer of the band a salary and years, the human club one of each
    /// (the keepers' of a market of one, a draw that moves nothing), and
    /// Germany's clubs their 72 picks of the Turniere: markets, pool,
    /// list and clubs come out as the original's, the generator where the
    /// original's stood after (775896).
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_new_game_opens_its_staff_markets_and_turniere_as_the_original() {
        let (Some(theirs), Some(mut ours)) = (first_turn(), first_turn()) else { return };
        for t in ours.teams.iter_mut() {
            t.put::<u8>(0x125, t.get::<u8>(0x125) & !1);
        }
        for k in 1..101 {
            if let Some(b) = ours.block_mut(&format!("0xbe17f8[{k}]")) {
                b[0x15] = 0;
            }
        }
        let humans = crate::statistics::human_clubs(&ours);
        assert!(!humans.is_empty());
        for c in humans {
            let t = ours.team_mut(u16::from(c.0), c.1 as u16).unwrap();
            let (co, keeper) = (t.co_trainer(), t.second_coach());
            assert!(co > 0 && keeper > 0, "the human club's posts filled");
            t.set_co_trainer(0);
            t.set_second_coach(0);
            for (pool, id) in [("0xbe3920", co), ("0xbe17f8", keeper)] {
                let b = ours.block_mut(&format!("{pool}[{id}]")).unwrap();
                assert_eq!(b[0x0c], 1, "{pool}[{id}]'s year");
                b[0x0c] = 0;
            }
            let p = ours.persons.get_mut(co as usize).unwrap();
            let mut bytes = p.bytes().to_vec();
            bytes[0x0c] = 0;
            *p = crate::records::Person::new(&bytes).unwrap();
        }
        let mut random = Random::from_state(1_739_958_953, 1_508_417_667);
        let start = random.clone();
        crate::staff_market::open_season(&mut ours, &mut random);
        assert_eq!(draws(&start, &random, 1000), Some(72), "the markets' draws");
        crate::tournament::open_preseason(&mut ours, &mut random);
        assert_eq!(random, Random::from_state(1_390_654_199, 816_249_522));
        assert_eq!(draws(&start, &random, 1000), Some(144));
        // The human's preparation OK hires the two proposed.
        crate::staff_market::hire_proposed(&mut ours);
        let mut names: Vec<String> = vec!["0x1c4be78".into()];
        names.extend((0..5).flat_map(|k| [format!("0x8e27a0[{k}]"), format!("0x8e2490[{k}]")]));
        names.extend((1..1500).map(|k| format!("0xbe3920[{k}]")));
        names.extend((1..101).map(|k| format!("0xbe17f8[{k}]")));
        for name in &names {
            assert_eq!(ours.block(name), theirs.block(name), "{name}");
        }
        for (i, (a, b)) in ours.teams.iter().zip(&theirs.teams).enumerate() {
            assert_eq!(a.bytes(), b.bytes(), "team {i}");
        }
        for (k, (a, b)) in ours.extras.iter().zip(&theirs.extras).enumerate() {
            assert_eq!(a.bytes(), b.bytes(), "extra {k}");
        }
    }
}

#[cfg(test)]
mod new_game_bookings {
    use super::*;

    /// The oracle's new game at its first turn (`runs/new-game/first-turn.an3`).
    fn first_turn() -> Option<Records> {
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle dump of a new game's first turn among the saves: ANSTOSS3_ORACLE is not set");
            return None;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/new-game/first-turn.an3");
        if !path.exists() {
            eprintln!("no oracle dump of a new game's first turn among the saves");
            return None;
        }
        Some(Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap())
    }

    /// A new game's season bookings drawn as the original's
    /// (`FUN_0042b2fc` in the calculation, the oracle's new game, its
    /// first-turn dump; trace index 775896 to 778647). The dump stands
    /// after the walk, so its clubs' shirt contracts are first taken back
    /// to none, as a new game's stand before it. From the generator as
    /// the original's stood, every one of the 2 741 moving draws comes
    /// in the original's order — the clearing's +0x1a4 and the
    /// manager's skill against +0x1b0 for each computer club, the
    /// planned clubs' stadium tenths, sponsor (its first season's money
    /// by a draw of four), shirt, boards, television, European
    /// television, +0x1a4, price, +0x4fc and +0x9e4, then the 288 bands
    /// of the kept countries' clubs (`FUN_00673131`) — and the generator
    /// ends where the original's did; the kept clubs come out as the
    /// original's, the planned clubs' signed contracts and drawn sums too.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_new_game_draws_its_bookings_as_the_original() {
        let (Some(theirs), Some(mut ours)) = (first_turn(), first_turn()) else { return };
        for t in ours.teams.iter_mut() {
            put::<u8>(t, 0x5a9, 0);
        }
        let mut random = Random::from_state(1_390_654_199, 816_249_522);
        let start = random.clone();
        clear_bookings(&mut ours, &mut random);
        assert_eq!(random, Random::from_state(283_834_103, 390_448_628));
        let mut count = start;
        assert_eq!((0..3000).position(|_| count == random || { count.below(2); false }), Some(2741), "the moving draws");
        let bytes: [usize; 9] = [0x509, 0x50a, 0x5a0, 0x5a1, 0x5a8, 0x5a9, 0x5b0, 0x5b1, 0x5f0];
        let words: [usize; 15] = [0x1a4, 0x4ec, 0x500, 0x510, 0x514, 0x518, 0x51c, 0x520, 0x524, 0x528, 0x5a4, 0x5e8, 0x5ec, 0x18c, 0x1a8];
        let (mut kept, mut planned_clubs) = (0, 0);
        for (i, (a, b)) in ours.teams.iter().zip(&theirs.teams).enumerate() {
            let country = a.country();
            if ours.countries.kind(usize::from(country)) == KEPT_KIND {
                assert_eq!(a.bytes(), b.bytes(), "kept club {i}");
                kept += 1;
            } else if country != 0 && ours.globals.played(i16::from(country)) && planned(a) {
                for at in bytes {
                    assert_eq!(club::<u8>(a, at), club::<u8>(b, at), "club {i} +{at:#x}");
                }
                for at in words {
                    assert_eq!(club::<i32>(a, at), club::<i32>(b, at), "club {i} +{at:#x}");
                }
                assert_eq!(club::<u16>(a, 0x4ea), club::<u16>(b, 0x4ea), "club {i} sponsor");
                assert_eq!(club::<u16>(a, 0x4fc), club::<u16>(b, 0x4fc), "club {i} +0x4fc");
                planned_clubs += 1;
            }
        }
        assert_eq!((kept, planned_clubs), (288, 71));
    }

    /// A new game's first season planned as the original's, whole club by
    /// whole club (`FUN_00672839`'s first-season branch through
    /// `FUN_0042b589` and `FUN_00673566`, the oracle's first-turn dump):
    /// before the walk a new game's clubs hold no shirt contract and
    /// nought at +0x5c4, which the walk sets. After it every one of the
    /// 108 clubs of the countries played stands as the original's —
    /// the season tickets' plan, the start's prices, the first league's
    /// sums, the offers by the first season's expected crowd, the
    /// perimeter advertising by the plan, a club's stadium sum with its
    /// reserve — but for two things the dump holds from later in the
    /// calculation: each reserve's +0x2c4 its club's +0x294 once more
    /// ([`walk_played_clubs`], `FUN_00775066`), and eleven clubs' squad
    /// sums (+0x17c the salaries, +0x180 the expected bonuses, +0x194
    /// the insurance), whose squads the dump has changed.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_new_game_plans_its_first_season_as_the_original() {
        let (Some(theirs), Some(mut ours)) = (first_turn(), first_turn()) else { return };
        for t in ours.teams.iter_mut() {
            put::<u8>(t, 0x5a9, 0);
            put::<u16>(t, 0x5c4, 0);
        }
        let mut random = Random::from_state(1_390_654_199, 816_249_522);
        clear_bookings(&mut ours, &mut random);
        assert_eq!(random, Random::from_state(283_834_103, 390_448_628));
        let squad_sums = [0x17c, 0x180, 0x194];
        let (mut played, mut reserves, mut squads) = (0, 0, 0);
        for (i, b) in theirs.teams.iter().enumerate() {
            let country = b.country();
            if country == 0 || !ours.globals.played(i16::from(country)) || ours.countries.kind(usize::from(country)) == KEPT_KIND {
                continue;
            }
            played += 1;
            let mut a = ours.teams[i].clone();
            if let Ok(l) = u16::try_from(b.linked()[0]) {
                add(&mut a, OTHER_INCOME, club::<i32>(theirs.team(u16::from(country), l).unwrap(), 0x294));
                reserves += 1;
            }
            if squad_sums.iter().any(|&at| club::<i32>(&a, at) != club::<i32>(b, at)) {
                for at in squad_sums {
                    put::<i32>(&mut a, at, club::<i32>(b, at));
                }
                squads += 1;
            }
            assert!(a.bytes() == b.bytes(), "club {i}: {:x?}", (0..a.bytes().len()).filter(|&k| a.bytes()[k] != b.bytes()[k]).map(|k| k + 0x20).collect::<Vec<_>>());
        }
        assert_eq!((played, reserves, squads), (108, 5, 11));
    }

    /// The new season's walk takes the clubs one by one (`FUN_0042b2fc`,
    /// `FUN_0042b424`): a club's shirts and plan are drawn before the next
    /// club's shirts, so the plans' draws stand among the shirts' and not
    /// all behind them — the original's walk opens with the first club's
    /// +0x1a4 below two (0x672ea3), before any shirt is drawn.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_seasons_walk_takes_the_clubs_one_by_one() {
        use crate::random::{record, recorded, Draw};
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        // Every shirt given up, so that the crowded positions draw theirs.
        let read = || {
            let mut records = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
            for player in &mut records.players {
                player.put::<u8>(0x223, 0);
            }
            records
        };
        record(true);
        number_shirts(&mut read(), &mut Random::new(7));
        let shirts = recorded();
        record(true);
        walk_clubs(&mut read(), None, &mut Random::new(7));
        let walked = recorded();
        record(false);
        let site = shirts.first().expect("shirts drawn").at;
        let is_shirt = |d: &Draw| (d.at.file(), d.at.line()) == (site.file(), site.line());
        assert!(shirts.iter().all(is_shirt));
        assert_eq!(walked.iter().filter(|d| is_shirt(d)).count(), shirts.len());
        let last_shirt = walked.iter().rposition(is_shirt).unwrap();
        let first_plan = walked.iter().position(|d| !is_shirt(d)).expect("plans drawn");
        assert!(first_plan < last_shirt, "the plans drawn from {first_plan}, the last shirt at {last_shirt}");
    }
}

#[cfg(test)]
mod bonus_morale_tests {
    use super::*;

    /// A club whose five rows came 400 lower each than last season's — a
    /// cut of 2 000 — takes it as `FUN_00673fda` says: twenty men drawn
    /// (a draw of three, then the man) one to three less content with the
    /// club, the team's mood twenty down, and two men drawn given the
    /// reason 4; the surcharge and the four sums unchanged draw nothing.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_cut_in_the_bonuses_costs_the_squad() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let tables = MoodTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let i = (0..records.teams.len())
            .find(|&i| {
                let t = &records.teams[i];
                t.humans() == [0, 0] && t.players().len() > 15 && t.mood() >= 40
            })
            .expect("a computer club with a squad");
        let squad = records.teams[i].players();
        let content = |r: &Records| squad.iter().map(|&id| i32::from(r.player(id).unwrap().contentment()[WITH_CLUB])).sum::<i32>();
        let (mood, before) = (records.teams[i].mood(), content(&records));
        let rows: Vec<u16> = (0..5).map(|k| club::<u16>(&records.teams[i], BONUS_ROWS_AT + 2 * k)).collect();
        for (k, &r) in rows.iter().enumerate() {
            put::<u16>(&mut records.teams[i], BONUS_ROWS_AT + 2 * k, r + 400);
        }
        let old = Bonuses::of(&records.teams[i]);
        for (k, &r) in rows.iter().enumerate() {
            put::<u16>(&mut records.teams[i], BONUS_ROWS_AT + 2 * k, r);
        }
        crate::random::record(true);
        bonus_morale(&mut records, i, old, Some(&tables), &mut Random::new(3));
        let draws = crate::random::recorded();
        crate::random::record(false);
        let squad_draw = squad.len() as u32;
        let ranges: Vec<u32> = draws.iter().map(|d| d.range).collect();
        let expected: Vec<u32> = (0..20).flat_map(|_| [3, squad_draw]).chain([squad_draw; 2]).collect();
        assert_eq!(ranges, expected);
        assert_eq!(records.teams[i].mood(), mood - 20);
        let lost = before - content(&records);
        assert!((20..=60).contains(&lost), "the squad {lost} less content with the club");
        let last: Vec<u16> = draws[40..].iter().map(|d| squad[d.result as usize]).collect();
        assert!(last.iter().all(|&id| records.player(id).unwrap().flags() & CUT_BONUSES != 0));
    }
}

#[cfg(test)]
mod refund_tests {
    use super::*;

    /// A German club promoted into its third level with its cash a mark in
    /// debt gets three to seven hundred thousand from one draw of five
    /// (`FUN_0042b53c`); the same club unpromoted, or promoted with its
    /// cash at nought, keeps it and draws nothing.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_promoted_club_in_debt_gets_fresh_cash() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let i = (0..records.teams.len())
            .find(|&i| records.teams[i].country() == GERMANY && records.teams[i].humans() == [0, 0])
            .expect("a German computer club");
        let mut try_with = |achieved: u16, level: u8, cash: i64| {
            let team = &mut records.teams[i];
            team.put::<u16>(ACHIEVEMENTS, achieved);
            team.set_level(level);
            put::<i64>(team, CASH, cash);
            crate::random::record(true);
            refund_promoted(&mut records, i, &mut Random::new(11));
            let draws: Vec<u32> = crate::random::recorded().iter().map(|d| d.range).collect();
            crate::random::record(false);
            (draws, club::<i64>(&records.teams[i], CASH))
        };
        let (draws, cash) = try_with(PROMOTED, 2, -1);
        assert_eq!(draws, [5]);
        assert!(cash % 100_000 == 0 && (300_000..=700_000).contains(&cash), "fresh cash {cash}");
        assert_eq!(try_with(0, 2, -1), (vec![], -1));
        assert_eq!(try_with(PROMOTED, 1, -1), (vec![], -1));
        assert_eq!(try_with(PROMOTED, 2, 0), (vec![], 0));
    }
}
