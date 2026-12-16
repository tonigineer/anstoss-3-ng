//! The players over the season's rollover, in the countries whose clubs
//! the game keeps without playing their leagues (the countries of the
//! second kind, `DAT_00ae61ae` = 2: the clubs abroad the market, the
//! scouts and the European cups draw on).
//!
//! The season's end closes every player's season there (`FUN_006b45c4`,
//! from `FUN_006b3ee0` between the humans' pay and the settlement): his
//! season's counters fall to nought — cards, goals, penalties and free
//! kicks, the keeper's saves, the bans served, the team of the day — a
//! suspension dated in the old season runs out, the contract's options
//! lapse in its last year, and a count of his seasons goes up
//! (`FUN_006b465f`, `FUN_0070665a`).
//!
//! The new season's first day then walks the same clubs again
//! (`FUN_00429418` behind `FUN_0077650c`, in `FUN_0065e659`): a contract
//! in its last year or run out is extended — three or four years, or two
//! and up to a third of the man's strength more — and from the second
//! season on every player grows or declines by his age and his talent
//! (`FUN_00706fea`), his new strength going into his half-season history.
//! Beside it every player's form of the season starts again from one
//! week of 10 (`FUN_0068b753`).
//!
//! The countries played close their players' seasons the same way at the
//! season's end, club by club with its reserve team (`FUN_006b4727`), and
//! open them at the new season's first day by a pass of their own
//! (`FUN_0077655c`, `FUN_007762cc`): the season's counters to nought
//! again — the league matches, assists and kinds of goals among them —,
//! a weak condition or freshness lifted, the loan's terms and some
//! reasons ended, and the form of the season and the last form set to
//! the form today.
//!
//! Players end their careers at the season's end — those of the played
//! countries who said they would (`FUN_0066d435`, a human club's in its
//! history) — and at the new season's start the kept countries' old men,
//! above 33 and a draw below 3 (`FUN_00429182`): out of their squads and
//! lists, their records into the pool new players are made from
//! (`FUN_0070de6c`, `FUN_0066d975`).
//!
//! The thin clubs' new players come from [`crate::newplayer`].
//!
//! The national legends a career's end would note (`FUN_0066df9e`, the
//! saved tables at `0x8e0f78` and `0x8e1d88`) stay empty in the original:
//! it notes a man only when his nickname's text (`FUN_006feb05`) is no
//! pointer at all, which it always is — so the replica notes none.
//!
//! Left out: the stadium byte the season's
//! end clears (`FUN_00638335`'s object +0x68); for the countries
//! played the computer clubs' contract renewals and their old men's
//! retirements (`FUN_004288d5`). (The contracts that run out are
//! [`crate::free_agents`].)
//! The original draws with its own generator, so the men
//! who grow are others than the original's.

use chrono::{Datelike, NaiveDate};

use crate::random::Random;
use crate::records::{Player, Records};

/// The countries the passes walk, from 1 (`DAT_00ae61ae`'s 0x75 bytes).
const COUNTRIES: usize = 0x75;
/// A country whose clubs are kept without their leagues being played.
const KEPT: u8 = 2;
/// Two words of the team record the season's end puts to nought (the
/// club object's +0xc06 and +0xc08, `FUN_0063b75a`).
const TEAM_SEASON_WORDS: [usize; 2] = [0x24c, 0x24e];

/// The day a suspension is dated on (R+0x1f2): the old season's days
/// run out, later ones move back by its 365.
const SEASON_DAYS: i16 = 365;
/// What the close puts to nought, one byte each: R+0x274 and +0x275, the
/// three goals, the league cards, the first cup and the first European
/// card byte with the cup's ban, the bans served and the team of the day,
/// penalties, free kicks and the keeper's pair, the next club's league.
const CLOSED_BYTES: [usize; 20] = [
    0x274, 0x275, 0x23c, 0x23d, 0x23e, 0x22c, 0x22d, 0x22e, 0x231, 0x234, 0x235, 0x267, 0x268,
    0x24b, 0x24c, 0x24d, 0x24e, 0x24f, 0x250, 0x14c,
];
/// The words it puts to nought: the form's sum, the next club's word at
/// R+0x14e and the knock's day (R+0x1de, the object's +0x2f).
const CLOSED_WORDS: [usize; 3] = [0x1e0, 0x14e, 0x1de];
/// A count of the seasons the rollover passes him through (the object's
/// +0x98): the close and the development raise it by one each; a man at
/// nought does not develop yet. The transfer list reads it too.
const SEASONS: usize = 0x161;
/// A byte the close raises one time in ten, up to 10 (the object's +0x09;
/// meaning not traced).
const STEP: usize = 0x27d;
const STEP_MOST: i8 = 10;
/// The picks' low four bits and two of the partner's bits go with the
/// season.
const PICKS_KEPT: u8 = 0xf0;
const PARTNER_KEPT: u8 = 0x9f;
/// The terms that lapse: the options in the contract's last year, the
/// European-cup clause and 0x800 always.
const OPTIONS: u16 = 0x3000;
const LAPSING: u16 = 0x0810;
/// His strength's history, a nibble each half-season.
const HISTORY: usize = 0x2bd;
const HISTORY_LEN: usize = 20;
/// The form the new season starts every player at, over one week
/// (`FUN_0068b753` walks ids 0 to 0x426c).
const FORM_START: (i16, u8) = (10, 1);
const FORM_PLAYERS: u16 = 0x426d;

/// The clubs of the kept countries, by country and number.
fn kept_clubs(records: &Records) -> Vec<(u16, u16)> {
    (1..COUNTRIES)
        .filter(|&c| records.countries.kind(c) == KEPT)
        .flat_map(|c| (0..records.countries.team_count(c).max(0)).map(move |n| (c as u16, n as u16)))
        .collect()
}

/// The players an amateur club of a country lists, `k` counted from its
/// teams' end (`0x1a1a698[slot][k]`: the count at the record's +0x37, the
/// ids from +0x38; `FUN_0063d949`, `FUN_006362a0`).
fn amateur_squad(records: &Records, country: u16, k: u16) -> Vec<u16> {
    const COUNT: usize = 0x17;
    const IDS: usize = 0x18;
    let slot = records.countries.slot(usize::from(country));
    let Some(b) = records.block(&format!("0x1a1a698[{slot}][{k}]")) else { return Vec::new() };
    let n = usize::from(b.get(COUNT).copied().unwrap_or(0));
    (0..n).filter_map(|i| b.get(IDS + 2 * i..IDS + 2 * i + 2)).map(|w| u16::from_le_bytes([w[0], w[1]])).collect()
}

/// The squad of a club, by id.
fn squad(records: &Records, country: u16, number: u16) -> Vec<u16> {
    records.team(country, number).map_or_else(Vec::new, |t| t.players())
}

/// The years his contract has left in `year`, as his object holds them:
/// none once run out.
fn years_left(player: &Player, year: i32) -> i8 {
    let left = (i32::from(player.contract() & 0xfff) - year) as i8;
    left.max(0)
}

/// The contract's year written back from the years left (`FUN_006364e7`'s
/// copy: the whole word).
fn set_years_left(player: &mut Player, year: i32, left: i8) {
    player.set_contract((i32::from(left) + year) as u16);
}

/// The season's end for the kept countries (`FUN_006b45c4`): every club
/// clears its two season words, every player of it closes his season
/// (`FUN_006b465f`), his suspension's day put to nought after.
pub fn close_kept(records: &mut Records, random: &mut Random) {
    let year = i32::from(records.globals.start_year());
    for (country, number) in kept_clubs(records) {
        if let Some(team) = records.team_mut(country, number) {
            for at in TEAM_SEASON_WORDS {
                team.put::<u16>(at, 0);
            }
        }
        for id in squad(records, country, number) {
            let Some(player) = records.player_mut(id) else { continue };
            close_player(player, year, random);
            player.set_sent_off_on(0);
        }
    }
}

/// A player's season closed (`FUN_0070665a`), in the season of `year`.
pub fn close_player(player: &mut Player, year: i32, random: &mut Random) {
    let left = years_left(player, year);
    let day = player.sent_off_on();
    if day <= SEASON_DAYS {
        player.set_sent_off_on(0);
        player.set_league_ban([0, 0]);
    } else {
        player.set_sent_off_on(day - SEASON_DAYS);
    }
    for at in CLOSED_BYTES {
        player.put::<u8>(at, 0);
    }
    for at in CLOSED_WORDS {
        player.put::<u16>(at, 0);
    }
    player.set_picks(player.picks() & PICKS_KEPT);
    let mut terms = player.terms();
    if left < 2 {
        terms &= !OPTIONS;
    }
    player.set_terms(terms & !LAPSING);
    player.put::<u8>(SEASONS, player.get::<u8>(SEASONS).wrapping_add(1));
    if random.below(10) == 0 && player.get::<i8>(STEP) < STEP_MOST {
        player.put::<i8>(STEP, player.get::<i8>(STEP) + 1);
    }
    player.set_partner(player.partner() & PARTNER_KEPT);
    set_years_left(player, year, left);
}

/// Before the season's deals every club of the countries played counts
/// a first season for its players who have none (`FUN_006b4459` per club,
/// `FUN_006b3f92`; the contracts that run out there are
/// [`crate::free_agents::release`]).
pub fn count_first_seasons(records: &mut Records) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            for id in squad(records, country, number) {
                if let Some(player) = records.player_mut(id).filter(|p| p.get::<u8>(SEASONS) == 0) {
                    player.put::<u8>(SEASONS, 1);
                }
            }
        }
    }
}

/// The played countries' clubs close their players' season at the
/// season's end (`FUN_006b44cb` per club, `FUN_006b4727`): a club that is
/// no reserve team clears its two season words and closes every player's
/// season (`FUN_0070665a`), and its reserve team, if it has one
/// (team +0x873), does the same, each with its staff standing run
/// down ([`close_staff`]). A club with no reserve team lets its old
/// amateurs go ([`retire_amateurs`]); then its youths close their season
/// ([`close_youths`]).
pub fn close_played(records: &mut Records, random: &mut Random) {
    let year = i32::from(records.globals.start_year());
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let Some(team) = records.team(country, number) else { continue };
            let [first, reserve] = team.linked();
            if first >= 0 {
                continue;
            }
            let count = records.countries.team_count(usize::from(country)).max(0) as u16;
            let reserve = u16::try_from(reserve).ok();
            let clubs = std::iter::once(number).chain(reserve.filter(|&r| r < count));
            for club in clubs.collect::<Vec<_>>() {
                if let Some(team) = records.team_mut(country, club) {
                    for at in TEAM_SEASON_WORDS {
                        team.put::<u16>(at, 0);
                    }
                }
                close_staff(records, country, club);
                for id in squad(records, country, club) {
                    if let Some(player) = records.player_mut(id) {
                        close_player(player, year, random);
                    }
                }
            }
            // A reserve past the country's teams is one of its amateur
            // clubs (`FUN_0063dd1c` loading it by `FUN_0063d949`): its
            // listed players close their season, nothing else of it.
            if let Some(k) = reserve.and_then(|r| r.checked_sub(count)) {
                for id in amateur_squad(records, country, k) {
                    if let Some(player) = records.player_mut(id) {
                        close_player(player, year, random);
                    }
                }
            }
            if reserve.is_none() {
                retire_amateurs(records, country as u8, number, random);
            }
            close_youths(records, country as u8, number);
        }
        // The country's youth leagues move their teams up and down
        // after its clubs (`FUN_006b44cb`'s `FUN_00670ac5`).
        crate::youth_league::close_season(records, country);
    }
}

/// An amateur this many years older than his strength ends his career
/// at the season's end, and past this age one draw in three
/// (`FUN_006b4727`); ids from this on are left alone.
const AMATEUR_YEARS_OVER: i32 = 0x1d;
const AMATEUR_OLD: i32 = 0x1e;
const AMATEUR_CHECKED_BELOW: u16 = 17000;

/// A club with no reserve team lets its old amateurs end their careers
/// (`FUN_006b4727` over the pool's amateurs, `FUN_00407ecd` and
/// `FUN_00408036`): one whose age (`FUN_006ff01b`) is above his strength
/// and 29, or one past 30 with a draw of three at nought, goes into the
/// pool (`FUN_0066d975`), gone from the club's lists
/// ([`crate::player_rankings::left`], `FUN_005dbeb7`); the others close
/// up in their order.
fn retire_amateurs(records: &mut Records, country: u8, number: u16, random: &mut Random) {
    let Some(today) = crate::free_agents::today(records) else { return };
    let [up, amateurs] = crate::youth::pool(records, country, number);
    let mut kept = Vec::with_capacity(amateurs.len());
    for id in amateurs {
        let Some(p) = records.player(id).filter(|_| id < AMATEUR_CHECKED_BELOW) else {
            kept.push(id);
            continue;
        };
        let age = crate::statistics::age_on(p, today);
        if i32::from(p.strength()) + AMATEUR_YEARS_OVER < age || age > AMATEUR_OLD && random.below(3) == 0 {
            crate::player_rankings::left(records, id, (u16::from(country), number));
            end_career(records, id, random);
        } else {
            kept.push(id);
        }
    }
    crate::youth::store_pool(records, country, number, &[up, kept]);
}

/// R+0x26f's bits a youth keeps into the next season (`FUN_006b4727`).
const YOUTH_BITS_KEPT: u8 = 0xf3;

/// A club's youths close their season (`FUN_006b4727`'s youth pass, the
/// year counted one on): each loses R+0x26f's bits 2 and 3 and his youth
/// goals (`FUN_00706cb1`), and of those supported (R+0x1b4 bit 30,
/// `FUN_00706ba6`) each class of next season (`FUN_0066b0c1`) keeps one:
/// the strongest, of equals the later in the list (`FUN_00706bc8`). The
/// club has made no youth of the new season yet (the youth team's +0x2c).
fn close_youths(records: &mut Records, country: u8, number: u16) {
    let next = i32::from(records.globals.start_year()) + 1;
    let (ids, _) = crate::youth::youths(records, country, number);
    crate::youth::set_made(records, country, number, 0);
    let mut holder: [Option<u16>; 3] = [None; 3];
    for id in ids {
        let Some(p) = records.player_mut(id) else { continue };
        p.set_retiring(p.retiring() & YOUTH_BITS_KEPT);
        crate::youth::clear_goals(p);
        if p.shown() & crate::youth::SUPPORTED == 0 {
            continue;
        }
        let strength = p.strength();
        let class = crate::youth::class_in(records, id, next);
        let drop = match holder[class] {
            None => None,
            Some(h) if records.player(h).is_some_and(|q| q.strength() > strength) => Some(id),
            Some(h) => Some(h),
        };
        if drop != Some(id) {
            holder[class] = Some(id);
        }
        if let Some(p) = drop.and_then(|d| records.player_mut(d)) {
            p.set_shown(p.shown() & !crate::youth::SUPPORTED);
        }
    }
}

/// The contract years of a staff block (the copy's +0xe of
/// `FUN_006317c6`, `FUN_00631a0e`; these blocks hold the struct from
/// +0x20).
const STAFF_YEARS: usize = 0x0c;

/// What the season's end does to a club's staff (`FUN_006b4d51`): the
/// co-trainer (team +0xa2, a person of `0xbe3920` up to 1499) and the
/// second coach (team +0xa4, one of `0xbe17f8` up to 100) each serve a
/// year of their contract. Where it stands at nought after the year — or
/// stood there already — the club lets the slot go; an id outside the
/// tables stands for nobody and leaves the slot too.
fn close_staff(records: &mut Records, country: u16, number: u16) {
    let Some(team) = records.team(country, number) else { return };
    let (co_trainer, coach) = (team.co_trainer(), team.second_coach());
    let mut gone = (false, false);
    for (k, id, pool, last) in [(0, co_trainer, "0xbe3920", 1499), (1, coach, "0xbe17f8", 100)] {
        if id == 0 {
            continue;
        }
        let mut left = None;
        if (1..=last).contains(&id) {
            crate::staff_market::edit(records, pool, id, |block| {
                left = Some(block[STAFF_YEARS]);
                block[STAFF_YEARS] = block[STAFF_YEARS].saturating_sub(1);
            });
        }
        let spent = left.is_none_or(|left| left <= 1);
        if k == 0 {
            gone.0 = spent;
        } else {
            gone.1 = spent;
        }
    }
    if gone == (false, false) {
        return;
    }
    if let Some(team) = records.team_mut(country, number) {
        if gone.0 {
            team.set_co_trainer(0);
        }
        if gone.1 {
            team.set_second_coach(0);
        }
    }
}

/// What the new season puts to nought of a played country's player
/// (`FUN_007762cc`), byte by byte: R+0x274 to +0x279, the goals, the
/// cards' first bytes, the goals' kinds, own goals, assists and joker
/// goals, the last match's, penalties, free kicks and the keeper's pair,
/// chances and home goals, the league matches and the two counts behind
/// them, the bans served and the team of the day, R+0x25e.
const OPENED_BYTES: [usize; 38] = [
    0x274, 0x275, 0x23c, 0x23d, 0x23e, 0x277, 0x278, 0x279, 0x252, 0x22c, 0x22d, 0x22e, 0x231,
    0x235, 0x241, 0x242, 0x243, 0x244, 0x246, 0x245, 0x247, 0x248, 0x267, 0x268, 0x24c, 0x24b,
    0x24e, 0x24d, 0x250, 0x24f, 0x253, 0x254, 0x255, 0x25e, 0x276, 0x249, 0x24a, 0x251,
];
/// A condition (in hundredths) or freshness this low is lifted.
const LOW: i32 = 30;
const LOWISH: i32 = 50;
const CONDITION_LIFT: [i16; 2] = [40, 20];
const FRESHNESS_LIFT: [i16; 2] = [50, 30];
/// Bit 11 of R+0x1b4: he smokes, his condition counts five less.
const SMOKES: u32 = 0x800;
/// The reasons the season takes from him (R+0x1b0's bits 0x40, 0x100
/// and 0x800), the terms' bits it ends (the loan's 0x100, 0x200, 0x400),
/// R+0x26f's bit 6.
const REASONS_ENDED: u32 = 0x940;
const TERMS_ENDED: u16 = 0x0700;
const RETIRING_KEPT: u8 = 0xbf;
/// R+0x23a, put to nought in every even year.
const EVEN_YEAR_BYTE: usize = 0x23a;

/// The new season opens a played country's player (`FUN_007762cc`).
pub fn open_player(player: &mut Player, year: i32) {
    for at in OPENED_BYTES {
        player.put::<u8>(at, 0);
    }
    player.put::<u16>(0x1de, 0);
    let condition = {
        let c = i32::from(player.condition()) / 100;
        if player.shown() & SMOKES == 0 { c } else if c < 5 { 0 } else { c - 5 }
    };
    let lift = if condition < LOW { Some(CONDITION_LIFT[0]) } else if condition < LOWISH { Some(CONDITION_LIFT[1]) } else { None };
    if let Some(by) = lift {
        player.set_condition((player.condition().saturating_add(by * 100)).clamp(0, 10000));
    }
    let freshness = {
        let f = player.freshness();
        let sum = f[0].wrapping_add(f[1]).wrapping_add(f[2]);
        if sum < 0 { 0 } else if sum <= 10000 { i32::from(sum) / 100 } else { 100 }
    };
    let lift = if freshness < LOW { Some(FRESHNESS_LIFT[0]) } else if freshness < LOWISH { Some(FRESHNESS_LIFT[1]) } else { None };
    if let Some(by) = lift {
        let mut f = player.freshness();
        f[0] = f[0].saturating_add(by * 100).clamp(0, 10000);
        player.set_freshness(f);
    }
    player.set_terms(player.terms() & !TERMS_ENDED);
    player.put::<u8>(SEASONS, player.get::<u8>(SEASONS).wrapping_add(1));
    crate::mood::clear_reasons(player, REASONS_ENDED);
    player.set_retiring(player.retiring() & RETIRING_KEPT);
    player.set_fined(0);
    if year % 2 == 0 {
        player.put::<u8>(EVEN_YEAR_BYTE, 0);
    }
}

/// The new season's first day for the played countries' players
/// (`FUN_0077655c` per club): a thin computer squad filled with youngsters
/// when the tables are at hand ([`crate::newplayer::fill_played_club`]), a
/// weak one lifted ([`crate::development::lift_weak`]), then each player
/// opened, his last form and his form of the season — one week of it —
/// his form today; in the first season only the club's renewal with new
/// youths and a spare amateur
/// ([`crate::newplayer::renew_club`]); and with the tables at hand the
/// overdraft the bank allows by the squad's worth (club +0x4f0,
/// `FUN_00622e08`). (The computer clubs' line-ups and the rest of
/// `FUN_0077655c` are not built.)
pub fn open_played(
    records: &mut Records,
    tables: Option<(&crate::contract::ContractTables, &crate::value::ValueTables)>,
    random: &mut Random,
) {
    let year = i32::from(records.globals.start_year());
    let [day, month, y] = records.globals.date();
    let today = NaiveDate::from_ymd_opt(i32::from(y), u32::from(month), u32::from(day));
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            if let Some(tables) = tables {
                crate::newplayer::fill_played_club(records, (country, number), tables, random);
            }
            crate::development::lift_weak(records, country, number, random);
            for id in squad(records, country, number) {
                let Some(player) = records.player_mut(id) else { continue };
                open_player(player, year);
                let form = crate::statistics::form_today(player);
                player.set_last_form(form as u8);
                player.set_season_form(i16::from(form as u8));
                player.set_season_form_weeks(1);
            }
            // The new game's first day gives the club two new youths and a
            // spare amateur (`FUN_0066bb26`, only while the season is the
            // first — `DAT_00b5cbc8`).
            if records.globals.seasons() == 1 {
                crate::newplayer::renew_club(records, (country as u8, number), random);
            }
            // The overdraft the bank allows by the squad's worth, a tenth
            // of it in 100.000s — with the stars standing in the records:
            // a rollover has cleared them (`FUN_0065e659`) before it gets
            // here, while the new game's pick stands and weighs a fifth.
            if let (Some((_, values)), Some(today)) = (tables, today) {
                let Some(team) = records.team(country, number) else { continue };
                let worth = crate::value::squad_worth(records, team, values, today, records.globals.stars());
                if let Some(team) = records.team_mut(country, number) {
                    team.set_overdraft((worth / 10 / OVERDRAFT_UNIT) as i16);
                }
            }
        }
    }
}

/// The overdraft's unit (`DAT_00a3b37c`).
const OVERDRAFT_UNIT: i64 = 100_000;

/// The transfer list (its block from the object's +0x20): an i16 count,
/// 400 entries of 0x1c bytes from +8, the player's id first.
const TRANSFER_LIST: &str = "0x1c49278";
const LISTED_FIRST: usize = 8;
const LISTED: usize = 0x1c;
const LISTED_MOST: usize = 400;
/// The human slots' watch lists: an i16 count, fifty entries of 16 bytes
/// from +4, the id first.
const WATCH_LISTS: usize = 4;
const WATCHED_FIRST: usize = 4;
const WATCHED: usize = 0x10;
/// The pool of ended careers new players are made from (`DAT_00b628d8`):
/// thirty counts by class, then 0x1964 entries of four bytes — the id,
/// the class (R+0x227), the main position.
const POOL: &str = "0xb628d8";
const POOL_ENTRIES: usize = 0x3c;
const POOL_SIZE: usize = 0x1964;
const CLASSES: usize = 30;
/// A class is sent on into the regeneration table once it holds this
/// many (the table at 0x8a00bc).
const POOL_FULL: [i16; CLASSES] = {
    let mut t = [20; CLASSES];
    let mut k = 0;
    while k < 10 {
        t[k] = 50;
        k += 1;
    }
    t
};
/// The regeneration table (`DAT_00b68ea8`, 9000 entries of four bytes)
/// and each class's range in it (`DAT_00b5cc08`, `DAT_00b5cc44`).
const REGENERATION: &str = "0xb68ea8";
const CLASS_FROM: usize = 0xb5cc08;
const CLASS_TO: usize = 0xb5cc44;
/// The option to swap a new pool entry's first name with one of his
/// class's (`DAT_00b5d159`).
const SWAP_NAMES: usize = 0xb5d159;
/// The first id the pool takes no more (the player-managers).
const POOLED_BELOW: u16 = 0x4269;
/// The human club's history kind of a career's end.
const CAREER_END: u8 = 7;
const RETIRES: u8 = 0x80;

/// A player out of the lists he stands in: the transfer list
/// (`FUN_00758f42`) and the human slots' watch lists (`FUN_004189c9`).
fn delist(records: &mut Records, id: u16) {
    let unlist = |block: &mut [u8], first: usize, size: usize, most: usize| {
        let count = usize::try_from(i16::from_le_bytes([block[0], block[1]])).unwrap_or(0).min(most);
        let id_at = |k: usize| u16::from_le_bytes([block[first + k * size], block[first + k * size + 1]]);
        if let Some(k) = (0..count).find(|&k| id_at(k) == id) {
            block.copy_within(first + (k + 1) * size..first + count * size, first + k * size);
            block[0..2].copy_from_slice(&((count - 1) as i16).to_le_bytes());
        }
    };
    delist_transfer(records, id);
    for slot in 0..WATCH_LISTS {
        if let Some(list) = records.block_mut(&format!("0xa4d0f8[{slot}]")).filter(|b| b.len() >= WATCHED_FIRST + 50 * WATCHED) {
            unlist(list, WATCHED_FIRST, WATCHED, 50);
        }
    }
}

/// A player off the transfer list only (`FUN_0075a636` → `FUN_00758f42`):
/// the entries behind his move up, all four hundred places through, the
/// last staying as it was.
pub(crate) fn delist_transfer(records: &mut Records, id: u16) {
    if let Some(list) = records.block_mut(TRANSFER_LIST).filter(|b| b.len() >= LISTED_FIRST + LISTED_MOST * LISTED) {
        let count = usize::try_from(i16::from_le_bytes([list[0], list[1]])).unwrap_or(0).min(LISTED_MOST);
        let id_at = |list: &[u8], k: usize| u16::from_le_bytes([list[LISTED_FIRST + k * LISTED], list[LISTED_FIRST + k * LISTED + 1]]);
        if let Some(k) = (0..count).find(|&k| id_at(list, k) == id) {
            list.copy_within(LISTED_FIRST + (k + 1) * LISTED..LISTED_FIRST + LISTED_MOST * LISTED, LISTED_FIRST + k * LISTED);
            list[0..2].copy_from_slice(&((count - 1) as i16).to_le_bytes());
        }
    }
}

/// A player of no club ends his career (`FUN_0066d93b` → `FUN_0066d975`):
/// off the lists, his retiring bits gone, into the pool.
pub(crate) fn end_career(records: &mut Records, id: u16, random: &mut Random) {
    delist(records, id);
    if let Some(p) = records.player_mut(id) {
        p.set_retiring(0);
    }
    if id < POOLED_BELOW {
        pool(records, id, random);
    }
}

/// A move into a human club's history (`FUN_0070e8c4` of kind 1 came or
/// 2 left): the year and week, his names, the other club, his strength
/// and position, no fee.
pub(crate) fn note_move(records: &mut Records, club: (u8, i16), id: u16, kind: u8, other: (u8, i16)) {
    let Some(slot) = u16::try_from(club.1)
        .ok()
        .and_then(|n| records.team(u16::from(club.0), n))
        .and_then(|t| usize::from(t.human()).checked_sub(1))
    else {
        return;
    };
    let Some(p) = records.player(id) else { return };
    let mut entry = career_end_entry(p, records.globals.start_year(), (records.globals.day() / 7) as u8);
    entry[3] = kind;
    entry[8] = other.0;
    entry[0xa..0xc].copy_from_slice(&other.1.to_le_bytes());
    if let Some(extra) = records.extras.get_mut(slot) {
        push_history(extra, entry);
    }
}

/// A class of the pool, or all of them (`None`), sent on into the
/// regeneration table (`FUN_0066dc8b`): from a random end of the pool,
/// each entry into the first free place of its class's range.
fn regenerate(records: &mut Records, class: Option<usize>, random: &mut Random) {
    let marked = |c: usize| class.is_none_or(|k| k == c);
    let mut start: [i16; CLASSES] = std::array::from_fn(|c| records.globals.get::<i16>(CLASS_FROM + 2 * c));
    let end: [i16; CLASSES] = std::array::from_fn(|c| records.globals.get::<i16>(CLASS_TO + 2 * c));
    let backwards = random.below(2) == 0;
    let (Some(mut pool), Some(mut table)) =
        (records.block(POOL).map(<[u8]>::to_vec), records.block(REGENERATION).map(<[u8]>::to_vec))
    else {
        return;
    };
    let order: Vec<usize> = if backwards { (0..POOL_SIZE).rev().collect() } else { (0..POOL_SIZE).collect() };
    for k in order {
        let at = POOL_ENTRIES + 4 * k;
        if pool.len() < at + 4 || u16::from_le_bytes([pool[at], pool[at + 1]]) == 0 {
            continue;
        }
        let c = usize::from(pool[at + 2]);
        if c >= CLASSES || !marked(c) {
            continue;
        }
        let mut j = start[c];
        while j < end[c] {
            let to = 4 * usize::try_from(j).unwrap_or(0);
            if table.len() >= to + 4 && u16::from_le_bytes([table[to], table[to + 1]]) == 0 {
                let n = i16::from_le_bytes([pool[2 * c], pool[2 * c + 1]]) - 1;
                pool[2 * c..2 * c + 2].copy_from_slice(&n.to_le_bytes());
                table[to..to + 4].copy_from_slice(&pool[at..at + 4]);
                pool[at..at + 4].fill(0);
                break;
            }
            j += 1;
        }
        start[c] = j + 1;
    }
    if let Some(b) = records.block_mut(POOL) {
        b.copy_from_slice(&pool);
    }
    if let Some(b) = records.block_mut(REGENERATION) {
        b.copy_from_slice(&table);
    }
}

/// An ended career into the pool (`FUN_0066d975`'s end): the first free
/// place takes him, by his class and position — a full pool first sends
/// every class on —; with the option set he swaps first names with one
/// of his class there; his class full, it is sent on.
fn pool(records: &mut Records, id: u16, random: &mut Random) {
    let Some(player) = records.player(id) else { return };
    let (class, position) = (player.get::<u8>(0x227), player.positions()[0]);
    let scan = |records: &Records| -> (Option<usize>, Vec<u16>) {
        let Some(b) = records.block(POOL) else { return (None, Vec::new()) };
        let mut free = None;
        let mut same = Vec::new();
        for k in 0..POOL_SIZE {
            let at = POOL_ENTRIES + 4 * k;
            let Some(e) = b.get(at..at + 4) else { break };
            let entry = u16::from_le_bytes([e[0], e[1]]);
            if entry == 0 {
                free = free.or(Some(k));
            } else if e[2] == class && same.len() < 100 {
                same.push(entry);
            }
        }
        (free, same)
    };
    let (mut free, same) = scan(records);
    if free.is_none() {
        regenerate(records, None, random);
        free = scan(records).0;
    }
    let Some(free) = free else { return };
    if !same.is_empty() && records.globals.get::<u8>(SWAP_NAMES) == 1 {
        let other = same[random.below(same.len() as u32) as usize];
        let names = (records.player(other).map(|p| p.first_name()), records.player(id).map(|p| p.first_name()));
        if let (Some(a), Some(b)) = names {
            records.player_mut(other).unwrap().set_first_name(b);
            records.player_mut(id).unwrap().set_first_name(a);
        }
    }
    let count = {
        let Some(b) = records.block_mut(POOL) else { return };
        let at = POOL_ENTRIES + 4 * free;
        b[at..at + 2].copy_from_slice(&id.to_le_bytes());
        b[at + 2] = class;
        b[at + 3] = position;
        let c = 2 * usize::from(class);
        let n = i16::from_le_bytes([b[c], b[c + 1]]) + 1;
        b[c..c + 2].copy_from_slice(&n.to_le_bytes());
        n
    };
    if POOL_FULL.get(usize::from(class)).is_some_and(|&full| count >= full) {
        regenerate(records, Some(usize::from(class)), random);
    }
}

/// A player ends his career at his club (`FUN_0070de6c`): gone from its
/// lists ([`crate::player_rankings::left`], `FUN_005dbeb7`), out of its
/// squad and its line-up (`FUN_0070e01a`, `FUN_0070d9c5`), off the
/// transfer list and the watch lists, his retiring bits gone, and into
/// the pool (`FUN_0066d975`). (His national legends, `FUN_0066df9e`, the
/// original never notes; the other lists he is taken from are not
/// built.)
pub fn retire(records: &mut Records, country: u16, number: u16, id: u16, random: &mut Random) {
    crate::player_rankings::left(records, id, (country, number));
    if let Some(team) = records.team_mut(country, number) {
        let squad: Vec<u16> = team.players().into_iter().filter(|&p| p != id).collect();
        team.set_players(&squad);
        let clear = |slots: &mut [u16]| slots.iter_mut().filter(|s| **s == id).for_each(|s| *s = 0);
        let mut lineup = team.lineup();
        clear(&mut lineup);
        team.set_lineup(lineup);
        let mut bench = team.bench();
        clear(&mut bench);
        team.set_bench(bench);
    }
    delist(records, id);
    if let Some(p) = records.player_mut(id) {
        p.set_retiring(0);
    }
    if id < POOLED_BELOW {
        pool(records, id, random);
    }
}

/// The countries whose clubs past their teams `FUN_00637e1f` lets go of
/// by their number (its jump table at 0x637ece): a number from the
/// country's team count on, else none.
const DROPPED_PAST_TEAMS: [u8; 11] = [0x0e, 0x10, 0x14, 0x18, 0x1c, 0x2f, 0x33, 0x39, 0x3b, 0x3f, 0x43];
/// The amateur clubs a played country keeps past its teams.
const AMATEUR_CLUBS: u16 = 0x28;
/// The national side's number.
const NATION: u16 = 200;

/// Whether the season's turn lets go of a club's men (`FUN_00637e1f`
/// giving 1): no national side; a club past its country's teams in the
/// countries of [`DROPPED_PAST_TEAMS`] and in the bonus country
/// (`DAT_00ae62f4`); any club of a country of no kind, the clubs abroad.
fn lets_go(records: &Records, country: u8, number: u16) -> bool {
    if number == NATION {
        return false;
    }
    let c = usize::from(country);
    let past_teams = i32::from(number) >= i32::from(records.countries.team_count(c));
    if DROPPED_PAST_TEAMS.contains(&country) {
        return past_teams;
    }
    if country != 0 && country == records.countries.get::<u8>(0xae62f4) {
        return past_teams;
    }
    records.countries.kind(c) == 0
}

/// The season's turn sends the men of the clubs the game keeps no
/// squads for into the pool (`FUN_00630a83`, turn state 5, between the
/// managers' season end and the staff's aging). First the played
/// countries' forty amateur clubs, the main country's and then the more
/// ones' (`FUN_006309d5` over `DAT_00b5cbb0` and `DAT_00b5cbb4`): each
/// loaded (`FUN_0063dd1c`, `FUN_0063d949`), its first man out of its squad
/// and line-up (`FUN_0070e01a`) into the pool (`FUN_0066d975`) until none
/// is left, given back. Then every country's clubs abroad, the countries
/// from 1 up and each by its number below `DAT_00ae5c22`
/// (`FUN_0042902e`): each loaded afresh draws its +0x9e
/// (`FUN_0063d5fa`, [`crate::transfer_week::load_abroad`]) — one of a
/// country of the first two kinds comes by its team or amateur record
/// and draws nothing — and, where [`lets_go`] says so, each of its men
/// goes into the pool (`FUN_006300cc`: `FUN_0066d964`, `FUN_006364cf`)
/// and its squad's count to nought; given back (`FUN_0063df96`), a club
/// abroad keeps the line-up its load laid ([`crate::sim::give_back_abroad`]).
/// (`FUN_006300cc`'s second case,
/// `FUN_00630688` thinning a squad to eleven, `FUN_00637e1f` never asks
/// for.)
pub fn release_unkept(records: &mut Records, pitch: &crate::lineup::Tables, random: &mut Random) {
    let more = usize::try_from(records.globals.more_count()).unwrap_or(0).min(4);
    let more_countries = records.globals.more_countries();
    let played = std::iter::once(records.globals.main_country()).chain(more_countries[..more].iter().copied());
    for country in played.collect::<Vec<_>>() {
        let Ok(country) = u16::try_from(country) else { continue };
        if records.countries.kind(usize::from(country)) != 1 {
            continue;
        }
        let first = records.countries.team_count(usize::from(country)).max(0) as u16;
        for number in first..first + AMATEUR_CLUBS {
            while let Some(id) = records.team(country, number).and_then(|t| t.players().first().copied()) {
                retire(records, country, number, id, random);
            }
        }
    }
    crate::amateur_club::release(records);
    for country in 1..COUNTRIES as u8 {
        let kept = matches!(records.countries.kind(usize::from(country)), 1 | 2);
        for number in 0..u16::from(records.abroad_count(country)) {
            if !kept {
                crate::transfer_week::load_abroad(random);
            }
            if lets_go(records, country, number) {
                let_go(records, (country, number), kept, random);
            }
            if !kept {
                crate::sim::give_back_abroad(records, pitch, (country, number));
            }
        }
    }
    crate::amateur_club::release(records);
}

/// Every man of a club [`lets_go`] names goes into the pool and its
/// squad's count to nought (`FUN_006300cc`).
fn let_go(records: &mut Records, (country, number): (u8, u16), kept: bool, random: &mut Random) {
    let squad = if kept {
        records.team(u16::from(country), number).map(|t| t.players())
    } else {
        records.abroad_squad(country, number)
    };
    for id in squad.unwrap_or_default() {
        end_career(records, id, random);
    }
    if kept {
        if let Some(team) = records.team_mut(u16::from(country), number) {
            team.set_players(&[]);
        }
    } else {
        records.set_abroad_squad(country, number, &[]);
    }
}

/// A career's end into a human club's history (`FUN_0070e8c4` of kind 7):
/// the year and week, his names, his strength and position, no club, no
/// fee; a full history drops its oldest.
fn note_career_end(records: &mut Records, country: u16, number: u16, id: u16) {
    let Some(slot) = records.team(country, number).and_then(|t| usize::from(t.human()).checked_sub(1)) else { return };
    let Some(p) = records.player(id) else { return };
    let entry = career_end_entry(p, records.globals.start_year(), (records.globals.day() / 7) as u8);
    if let Some(extra) = records.extras.get_mut(slot) {
        push_history(extra, entry);
    }
}

const HISTORY_COUNT: usize = 0xdde;
const HISTORY_LIST: usize = 0xde0;
const HISTORY_ENTRY: usize = 0x14;
const HISTORY_MOST: i16 = 100;

fn career_end_entry(p: &Player, year: u16, week: u8) -> [u8; HISTORY_ENTRY] {
    let mut e = [0u8; HISTORY_ENTRY];
    e[0..2].copy_from_slice(&year.to_le_bytes());
    e[2] = week;
    e[3] = CAREER_END;
    e[4..6].copy_from_slice(&p.first_name().to_le_bytes());
    e[6..8].copy_from_slice(&p.last_name().to_le_bytes());
    e[0xc] = p.strength();
    e[0xd] = p.positions()[0];
    e
}

pub(crate) fn push_history(extra: &mut crate::records::Extra, entry: [u8; HISTORY_ENTRY]) {
    let mut count = extra.get::<i16>(HISTORY_COUNT).clamp(0, HISTORY_MOST);
    if count == HISTORY_MOST {
        for k in 0..usize::from(HISTORY_MOST as u16) - 1 {
            let next: [u8; HISTORY_ENTRY] = extra.get(HISTORY_LIST + (k + 1) * HISTORY_ENTRY);
            extra.put(HISTORY_LIST + k * HISTORY_ENTRY, next);
        }
        count = HISTORY_MOST - 1;
    }
    extra.put(HISTORY_LIST + count as usize * HISTORY_ENTRY, entry);
    extra.put(HISTORY_COUNT, count + 1);
}

/// How many of a club's leaving players the notice names (`FUN_0066d435`
/// keeps ten of each club at `0xa32206`).
pub const FAREWELLS_SHOWN: usize = 10;
/// The human clubs the notice has pages for.
pub const FAREWELL_CLUBS: usize = 4;

/// The human clubs' players who end their careers with the season, as
/// its notice names them (`FUN_0066d435`'s first walk into the block at
/// `0xa321f4` that dialog 152 copies, event 0xcd): each human club with
/// any man retiring (R+0x26f's bit 7), by country and number, and the
/// first ten of them in its squad's order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Farewells {
    pub clubs: [(u8, i16); FAREWELL_CLUBS],
    pub players: [[u16; FAREWELLS_SHOWN]; FAREWELL_CLUBS],
    pub count: u8,
}

/// The notice of the careers the season's end will close, before they
/// close (`FUN_0066d435` posts event 0xcd ahead of its retirements); none
/// when no human club loses a man.
pub fn farewells(records: &Records) -> Option<Farewells> {
    let mut notice = Farewells::default();
    for (country, number) in crate::statistics::human_clubs(records) {
        let k = usize::from(notice.count);
        if k == FAREWELL_CLUBS {
            break;
        }
        let Ok(team) = u16::try_from(number) else { continue };
        let leaving: Vec<u16> = squad(records, u16::from(country), team)
            .into_iter()
            .filter(|&id| records.player(id).is_some_and(|p| p.retiring() & RETIRES != 0))
            .collect();
        if leaving.is_empty() {
            continue;
        }
        notice.clubs[k] = (country, number);
        for (slot, &id) in notice.players[k].iter_mut().zip(&leaving) {
            *slot = id;
        }
        notice.count += 1;
    }
    (notice.count > 0).then_some(notice)
}

/// The season's end retires the players who said they would end their
/// careers (R+0x26f's bit 7; `FUN_0066d435`): the human clubs' first,
/// each into his club's history, then every club's of the countries
/// played (`FUN_0066d815`). (The human's notice of them, event 0xcd, is
/// [`farewells`], taken before.)
pub fn retire_announced(records: &mut Records, random: &mut Random) {
    let retiring = |records: &Records, country: u16, number: u16| -> Vec<u16> {
        squad(records, country, number)
            .into_iter()
            .filter(|&id| records.player(id).is_some_and(|p| p.retiring() & RETIRES != 0))
            .collect()
    };
    for (country, number) in crate::statistics::human_clubs(records) {
        let (country, Ok(number)) = (u16::from(country), u16::try_from(number)) else { continue };
        for id in retiring(records, country, number) {
            note_career_end(records, country, number, id);
            retire(records, country, number, id, random);
        }
    }
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            for id in retiring(records, country, number) {
                retire(records, country, number, id, random);
            }
        }
    }
}

/// Every player's form of the season back at one week of 10
/// (`FUN_0068b753`, at the new season's first init).
pub fn restart_form(records: &mut Records) {
    for id in 0..FORM_PLAYERS {
        let Some(player) = records.players.get_mut(usize::from(id)) else { continue };
        player.set_season_form(FORM_START.0);
        player.set_season_form_weeks(FORM_START.1);
    }
}

/// The new season's first day for the kept countries (`FUN_00429418`):
/// per club the contracts in their last year or run out extended, and
/// from the second season on every player developed (`FUN_00429182`).
pub fn open_kept(
    records: &mut Records,
    tables: Option<(&crate::contract::ContractTables, &crate::value::ValueTables)>,
    random: &mut Random,
) {
    let year = i32::from(records.globals.start_year());
    let today = {
        let [day, month, y] = records.globals.date();
        NaiveDate::from_ymd_opt(i32::from(y), u32::from(month), u32::from(day))
    };
    let developing = records.globals.seasons() > 1;
    for (country, number) in kept_clubs(records) {
        // From the second season on the old men end their careers: above
        // 33 and a draw below 3 (`FUN_00429182`'s first loop).
        if developing && let Some(today) = today {
            let old: Vec<u16> = squad(records, country, number)
                .into_iter()
                .filter(|&id| {
                    let age = records.player(id).map_or(0, |p| crate::statistics::age_on(p, today));
                    random.below(3) as i32 + 33 < age
                })
                .collect();
            for id in old {
                retire(records, country, number, id, random);
            }
        }
        let ids = squad(records, country, number);
        let mut by_position = [0i16; 11];
        for &id in &ids {
            let Some(player) = records.player_mut(id) else { continue };
            let mut left = years_left(player, year);
            match left {
                0 => left += 3 + random.below(2) as i8,
                1 => left += 2 + random.below(u32::from(player.strength()) / 3) as i8,
                _ => {}
            }
            set_years_left(player, year, left);
            by_position[usize::from(player.positions()[0]).min(10)] += 1;
        }
        // A thin squad takes new players (`FUN_00429182` → `FUN_0066ca21`):
        // two keepers below 28 men with fewer than two, and below 16 one
        // for every position under its least.
        if let Some(tables) = tables {
            let club = (country, number);
            if ids.len() < KEPT_THIN && by_position[1] < 2 {
                for _ in 0..2 {
                    crate::newplayer::for_kept_club(records, club, Some(1), tables, random);
                }
            }
            if squad(records, country, number).len() < KEPT_SHORT {
                for position in 2..11u8 {
                    if by_position[usize::from(position)] < i16::from(KEPT_LEAST[usize::from(position)]) {
                        crate::newplayer::for_kept_club(records, club, Some(position), tables, random);
                    }
                }
            }
        }
        let ids = squad(records, country, number);
        let Some(today) = today.filter(|_| developing) else { continue };
        for &id in &ids {
            if let Some(player) = records.player_mut(id) {
                develop(player, today, random);
            }
        }
    }
}

/// A new game's first contracts (`FUN_0065e429`, `FUN_0065e659` in the
/// first season only): every club of every country, its players in their
/// squad's order, takes the salary its man would ask (`FUN_00708012`, in
/// thousands of `DAT_00a3b3e4`) and 10 to 49 hundredths of it more by a
/// draw in 40; an eighth of it for playing, a tenth for a striker's goal
/// and a twentieth for a midfielder's (others keep theirs), no fixed fee,
/// no terms. A draw in 100 sets the years: below 20 one for a man of
/// strength below 10, else two; below 40 two, below 80 three, else four —
/// a country not played (`FUN_00676c03`) never below 20.
pub fn first_contracts(
    records: &mut Records,
    tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
    random: &mut Random,
) {
    let year = records.globals.start_year();
    let today = {
        let [day, month, y] = records.globals.date();
        NaiveDate::from_ymd_opt(i32::from(y), u32::from(month), u32::from(day))
    };
    let played = crate::opponent::played_nations(records);
    for country in 1..COUNTRIES {
        let kept = !played.contains(&(country as u16));
        for number in 0..records.countries.team_count(country).max(0) {
            for id in squad(records, country as u16, number as u16) {
                let Some(p) = records.player(id) else { continue };
                let age = today.map_or(0, |t| crate::statistics::age_on(p, t));
                let form = crate::statistics::form_today(p);
                let signee = crate::contract::Signee::of(p, age, form, tables.1, false, year);
                let asked = (tables.0.demand(&signee) as u32 / SALARY_UNIT) as u16;
                let more = (random.below(40) + 10) * u32::from(asked) / 100;
                let salary = asked.wrapping_add(more as u16);
                let mut draw = random.below(100);
                if kept && draw < 20 {
                    draw = 20;
                }
                let Some(p) = records.player_mut(id) else { continue };
                let years = match draw {
                    ..20 if p.strength() < 10 => 1,
                    ..40 => 2,
                    ..80 => 3,
                    _ => 4,
                };
                p.set_salary(salary);
                p.set_appearance_bonus(salary >> 3);
                match p.positions()[0] {
                    10 => p.set_goal_bonus(salary / 10),
                    9 => p.set_goal_bonus(salary / 20),
                    _ => {}
                }
                p.set_fixed_fee(0);
                p.set_terms(0);
                p.set_contract(year + years);
            }
        }
    }
}

/// The unit the salaries are kept in (`DAT_00a3b3e4`).
const SALARY_UNIT: u32 = 1000;

/// A kept club this thin takes two keepers when it has fewer than two, this
/// short one man for each position under its least (`DAT_008773e0`).
const KEPT_THIN: usize = 28;
const KEPT_SHORT: usize = 16;
const KEPT_LEAST: [u8; 11] = [0, 2, 1, 3, 1, 1, 2, 2, 1, 2, 3];

/// The regeneration of one class (`FUN_0066dc8b`).
pub(crate) fn regenerate_class(records: &mut Records, class: usize, random: &mut Random) {
    regenerate(records, Some(class), random);
}

/// The strength a talent reaches at most (`FUN_006ff4c0`): 12 for the
/// greatest, 11, 10, 9, 8 for none.
pub(crate) fn top_strength(talent: i8) -> u8 {
    match talent {
        0 => 12,
        1 => 11,
        3 => 9,
        4 => 8,
        _ => 10,
    }
}

/// A season's growth or decline (`FUN_00706fea`): by his age the chances
/// to gain a point (three times the first figure in 200) or else lose one
/// (the second in 100) — 60/0 below 22, 40/5 below 26, 30/20 below 30,
/// 10 and 10 for a keeper or a defender, else 40, below 34, 0/60 below
/// 40, then 0/100 — weighed by his talent; never above what his talent
/// reaches (a 13 stays at most 13), never below 1. His first season only
/// starts the count.
pub fn develop(player: &mut Player, today: NaiveDate, random: &mut Random) {
    let seasons = player.get::<u8>(SEASONS);
    if seasons == 0 {
        player.put::<u8>(SEASONS, 1);
        return;
    }
    let old = player.strength();
    let age = crate::statistics::age_on(player, today);
    let (mut up, mut down): (u16, u16) = match age {
        ..22 => (60, 0),
        22..26 => (40, 5),
        26..30 => (30, 20),
        30..34 => (10, if matches!(player.positions()[0], 1 | 2) { 10 } else { 40 }),
        34..40 => (0, 60),
        _ => (0, 100),
    };
    let talent = player.talent();
    match talent as u8 {
        0 => {
            if age < 25 {
                up += up / 2;
            } else if age < 29 {
                up += up >> 2;
            }
        }
        1 => {
            if old < 12 {
                if age < 25 {
                    up += up >> 2;
                }
            } else {
                up = 0;
            }
        }
        3 => {
            if old > 8 {
                up = 0;
            }
            down += down >> 2;
        }
        4 => {
            if old > 7 {
                up = 0;
            }
            down += down / 2;
        }
        _ => {
            if old > 9 {
                up = 0;
            }
        }
    }
    let mut strength = old;
    if (random.below(200) as i16) < (up * 3) as i16 {
        strength += 1;
    } else if (random.below(100) as i16) < down as i16 && strength > 1 {
        strength -= 1;
    }
    if old == 13 {
        strength = strength.min(13);
    } else {
        strength = strength.min(top_strength(talent));
    }
    strength = strength.max(1);
    player.set_strength(strength);
    player.put::<u8>(SEASONS, seasons.wrapping_add(1));
    note_strength(player, strength);
}

/// His strength into the next free nibble of the history (`FUN_00705001`).
/// A full history moves on by a byte first — and the original then writes
/// the nibble one byte behind it, into the first byte of the form's ring,
/// which the replica does as well.
pub(crate) fn note_strength(player: &mut Player, strength: u8) {
    let byte = |player: &Player, k: usize| player.get::<u8>(HISTORY + k);
    let mut k = 0;
    while k < HISTORY_LEN && byte(player, k) & 0xf != 0 && byte(player, k) & 0xf0 != 0 {
        k += 1;
    }
    if k == HISTORY_LEN {
        for i in 0..HISTORY_LEN - 1 {
            let next = byte(player, i + 1);
            player.put::<u8>(HISTORY + i, next);
        }
        player.put::<u8>(HISTORY + HISTORY_LEN - 1, 0);
    }
    let b = byte(player, k);
    let b = if b & 0xf == 0 { b | strength } else { b | strength << 4 };
    player.put::<u8>(HISTORY + k, b);
}

/// The humans' appointment lists (`DAT_01b9ffc8`, one of 0x11a bytes per
/// slot: a count, then 20 entries of 14 bytes — day, month, year, kind,
/// a value, the player).
pub(crate) const APPOINTMENTS: &str = "0x1b9ffc8";
pub(crate) const APPOINTMENT_LIST: usize = 0x11a;
pub(crate) const APPOINTMENT: usize = 14;
const APPOINTMENTS_MOST: usize = 20;
/// A child's birthday among the player's (record +0x174, four bytes each).
const CHILDREN_BIRTHDAYS: usize = 0x174;

/// An appointment into a human's list by its date (`FUN_006a6a37`): before
/// the first not earlier (`FUN_004379d0`), the later ones moved up one —
/// from the second last, so the last one is lost as in the original — and
/// the count up to 20 at most; none with the list's first 20 earlier.
fn add_appointment(list: &mut [u8], entry: [u8; APPOINTMENT]) {
    let count = usize::from(u16::from_le_bytes([list[0], list[1]])).min(APPOINTMENTS_MOST);
    let at = |i: usize| 2 + i * APPOINTMENT;
    let key = |e: &[u8]| (u16::from_le_bytes([e[2], e[3]]), e[1], e[0]);
    let mut i = 0;
    while i < count && key(&entry) > key(&list[at(i)..at(i) + APPOINTMENT]) {
        i += 1;
    }
    if i >= APPOINTMENTS_MOST {
        return;
    }
    let mut j = count as isize - 2;
    while j >= i as isize {
        let j0 = j as usize;
        list.copy_within(at(j0)..at(j0) + APPOINTMENT, at(j0 + 1));
        j -= 1;
    }
    list[at(i)..at(i) + APPOINTMENT].copy_from_slice(&entry);
    let count = (count + 1).min(APPOINTMENTS_MOST) as u16;
    list[..2].copy_from_slice(&count.to_le_bytes());
}

/// An appointment into the list of a club's human slot, 1 to 4 (club
/// +0x11de, the team's +0xb5): `FUN_006a694b` reads the list,
/// [`add_appointment`] puts it in, `FUN_006a69a6` writes it back — for any
/// other club nothing.
pub(crate) fn book_appointment(records: &mut Records, human: u8, entry: [u8; APPOINTMENT]) {
    let Some(slot) = usize::from(human).checked_sub(1).filter(|&s| s < 4) else { return };
    if let Some(block) = records.block_mut(APPOINTMENTS)
        && let Some(list) = block.get_mut(slot * APPOINTMENT_LIST..(slot + 1) * APPOINTMENT_LIST)
    {
        add_appointment(list, entry);
    }
}

pub(crate) fn appointment(day: u8, month: u8, year: u16, kind: u16, value: u16, id: u16) -> [u8; APPOINTMENT] {
    let mut e = [0; APPOINTMENT];
    e[0] = day;
    e[1] = month;
    e[2..4].copy_from_slice(&year.to_le_bytes());
    e[4..6].copy_from_slice(&kind.to_le_bytes());
    e[6..8].copy_from_slice(&value.to_le_bytes());
    e[8..10].copy_from_slice(&id.to_le_bytes());
    e
}

/// The players' appointments at the season's turn (`FUN_006a8371`, last
/// in the new season's block): for each human with a club, every squad
/// player (`FUN_006a810a`): a German 19-year-old at a German club is called
/// up two times in three (kind 0x66 on 14.7., kind 0x67 of 0x50 on 1.5.
/// next year); any other has his birthday one time in 40 (kind 100, not in
/// July and August of the first pre-season with the option `DAT_00b5d19a`
/// set), and a father one time in 100 a child's (kind 0x68, a child drawn,
/// unless the first pre-season stands still, `FUN_005ef56c`) — each in
/// this year still to come, else in the next.
pub fn appointments(records: &mut Records, random: &mut Random) {
    let year = records.globals.start_year();
    // The new season's first day (`FUN_00676992`); the year its
    // `DAT_00b5cbde`, as NewSeason000 has both.
    let today = crate::calendar::date(i32::from(year), 0);
    for (slot, held) in records.globals.slots().iter().copied().enumerate() {
        if held == 0 || slot >= 4 {
            continue;
        }
        club_appointments(records, slot, today, year, random);
    }
}

/// One human's club's players' appointments (`FUN_006a810a` on the
/// club), from `today` on in the game's `year`.
pub(crate) fn club_appointments(records: &mut Records, slot: usize, today: NaiveDate, year: u16, random: &mut Random) {
    const GERMANY: u8 = 0xe;
    let (day, month) = (today.day() as u8, today.month() as u8);
    let option = records.globals.get::<i16>(0xb5d19a);
    let (country, number) = (records.managers[slot].country(), records.managers[slot].team());
    if country == 0 {
        return;
    }
    let quiet = crate::event_text::quiet(records);
    let mut entries = Vec::new();
    for id in squad(records, country, number) {
        let Some(p) = records.player(id).filter(|_| id < 0x4269) else { continue };
        // `FUN_006a8410`: still to come this year (by day and month).
        let when = |(d, m): (u8, u8)| if (m, d) >= (month, day) { year } else { year + 1 };
        if country as u8 == GERMANY && p.nation() == GERMANY && crate::statistics::age_on(p, today) == 19 {
            if random.below(3) < 2 {
                entries.push(appointment(14, 7, year, 0x66, 0, id));
                entries.push(appointment(1, 5, year + 1, 0x67, 0x50, id));
            }
            continue;
        }
        if random.below(0x28) == 0 {
            let (d, m) = (p.birth_day(), p.birth_month());
            if option != 1 || !(7..=8).contains(&m) {
                entries.push(appointment(d, m, when((d, m)), 100, 0, id));
            }
        }
        let children = p.children();
        if children > 0 && random.below(100) == 0 && !quiet {
            let at = CHILDREN_BIRTHDAYS + 4 * random.below(children as u32) as usize;
            let (d, m): (u8, u8) = (p.get(at), p.get(at + 1));
            entries.push(appointment(d, m, when((d, m)), 0x68, 0, id));
        }
    }
    if let Some(block) = records.block_mut(APPOINTMENTS) {
        let list = &mut block[slot * APPOINTMENT_LIST..(slot + 1) * APPOINTMENT_LIST];
        for e in entries {
            add_appointment(list, e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_appointment_goes_in_by_its_date_and_drops_the_last() {
        let mut list = [0u8; APPOINTMENT_LIST];
        add_appointment(&mut list, appointment(1, 9, 2000, 100, 0, 1));
        add_appointment(&mut list, appointment(1, 10, 2000, 100, 0, 2));
        add_appointment(&mut list, appointment(1, 8, 2000, 100, 0, 3));
        let ids: Vec<u16> = (0..3).map(|i| u16::from_le_bytes([list[2 + i * 14 + 8], list[2 + i * 14 + 9]])).collect();
        // Before 1 and 2, 1 moved onto 2's place, 2 lost, the third stale.
        assert_eq!(list[0], 3);
        assert_eq!(ids, [3, 1, 0]);
    }

    /// On the original's NewSeason000 every played club's overdraft is a
    /// tenth of its squad's worth in 100.000s, reckoned on the season's
    /// first day without the stars, which the new season has cleared.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_overdraft_is_the_squads_worth_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let n = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let [day, month, year] = n.globals.date();
        let today = NaiveDate::from_ymd_opt(i32::from(year), u32::from(month), u32::from(day)).unwrap();
        let mut clubs = 0;
        for country in crate::opponent::played_nations(&n) {
            for number in 0..n.countries.team_count(usize::from(country)).max(0) as u16 {
                let team = n.team(country, number).unwrap();
                let worth = crate::value::squad_worth(&n, team, &data.rules.value, today, [0; 11]);
                assert_eq!((worth / 10 / OVERDRAFT_UNIT) as i16, team.overdraft(), "{country}/{number}");
                clubs += 1;
            }
        }
        assert!(clubs > 200);
    }

    fn player() -> Player {
        Player::new(&vec![0u8; Player::SIZE]).unwrap()
    }

    #[test]
    fn the_close_empties_the_season() {
        let mut p = player();
        p.set_goals([4, 1, 2]);
        p.set_league_cards([3, 1, 0]);
        p.set_penalties([2, 1]);
        p.set_of_the_day(5);
        p.set_season_form(120);
        p.set_sent_off_on(200);
        p.set_league_ban([2, 0x80]);
        p.set_picks(0x2f);
        p.set_partner(0xe3);
        p.set_contract(2026);
        p.set_terms(0x3811);
        p.put::<u8>(SEASONS, 3);
        close_player(&mut p, 2025, &mut Random::new(1));
        assert_eq!((p.goals(), p.league_cards(), p.penalties()), ([0; 3], [0; 3], [0; 2]));
        assert_eq!((p.of_the_day(), p.season_form()), (0, 0));
        assert_eq!((p.sent_off_on(), p.league_ban()), (0, [0, 0]), "the old season's ban runs out");
        assert_eq!((p.picks(), p.partner()), (0x20, 0x83));
        assert_eq!(p.terms(), 0x0001, "the options lapse in the contract's last year");
        assert_eq!((p.get::<u8>(SEASONS), p.contract()), (4, 2026));
        // A ban dated in the next season moves back by its days; the
        // options of a longer contract stay.
        p.set_sent_off_on(400);
        p.set_league_ban([1, 0]);
        p.set_contract(2028);
        p.set_terms(0x3000);
        close_player(&mut p, 2025, &mut Random::new(1));
        assert_eq!((p.sent_off_on(), p.league_ban(), p.terms()), (35, [1, 0], 0x3000));
    }

    #[test]
    fn a_player_develops_within_his_talent() {
        let today = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        let mut random = Random::new(3);
        let born = |p: &mut Player, year: u16| {
            p.set_birth_day(1);
            p.set_birth_month(1);
            p.set_birth_year(year);
        };
        // His first season only starts the count.
        let mut p = player();
        p.set_strength(5);
        develop(&mut p, today, &mut random);
        assert_eq!((p.strength(), p.get::<u8>(SEASONS), p.get::<u8>(HISTORY)), (5, 1, 0));
        // A young talent climbs, never past twelve.
        let mut p = player();
        born(&mut p, 2007);
        p.set_strength(10);
        p.put::<u8>(SEASONS, 1);
        for _ in 0..12 {
            develop(&mut p, today, &mut random);
        }
        assert_eq!(p.strength(), 12, "nineteen with the greatest talent");
        assert_eq!(p.get::<u8>(SEASONS), 13);
        // An old man without talent sinks, never below one; a weak
        // talent's strength falls back to its top at once.
        let mut p = player();
        born(&mut p, 1980);
        p.set_talent(4);
        p.set_strength(9);
        p.put::<u8>(SEASONS, 1);
        develop(&mut p, today, &mut random);
        assert!(p.strength() <= 8, "talent 4 reaches eight");
        for _ in 0..20 {
            develop(&mut p, today, &mut random);
        }
        assert_eq!(p.strength(), 1);
        // A thirteen stays at most thirteen.
        let mut p = player();
        born(&mut p, 2008);
        p.set_strength(13);
        p.put::<u8>(SEASONS, 1);
        develop(&mut p, today, &mut random);
        assert_eq!(p.strength(), 13);
    }

    #[test]
    fn the_history_takes_a_nibble_a_season() {
        let mut p = player();
        note_strength(&mut p, 7);
        note_strength(&mut p, 8);
        note_strength(&mut p, 9);
        assert_eq!((p.get::<u8>(HISTORY), p.get::<u8>(HISTORY + 1)), (0x87, 0x09));
        // Full, it moves on by a byte and the nibble lands behind it.
        for k in 0..HISTORY_LEN {
            p.put::<u8>(HISTORY + k, 0x55);
        }
        note_strength(&mut p, 6);
        assert_eq!(p.get::<u8>(HISTORY + HISTORY_LEN - 1), 0);
        assert_eq!(p.get::<u8>(HISTORY + HISTORY_LEN), 0x06, "the form ring's first byte");
    }

    /// The kept countries' players over the original's pair: SeasonEnd364
    /// (its last day before the season end) closed and opened by the
    /// replica against NewSeason000. Every player still in a squad in both
    /// — each game retires its old men by its own draws — stands with his season's counters as the original's, the same count
    /// of seasons, his contract extended within the draws' reach and his
    /// strength at most a point from where it was.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_kept_countries_roll_over_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        let mut random = Random::new(7);
        close_kept(&mut ours, &mut random);
        crate::settlement::open_season(&mut ours, &mut random);
        let year = i32::from(theirs.globals.start_year());
        let mut compared = 0;
        for (country, number) in kept_clubs(&before) {
            let (after, ours_after) = (squad(&theirs, country, number), squad(&ours, country, number));
            // Both games' draws retire the old men their own way.
            for id in squad(&before, country, number).into_iter().filter(|id| after.contains(id) && ours_after.contains(id)) {
                let (o, x, y) = (before.player(id).unwrap(), ours.player(id).unwrap(), theirs.player(id).unwrap());
                if o.birthday() != y.birthday() {
                    continue;
                }
                compared += 1;
                for at in CLOSED_BYTES.into_iter().chain([0x22f, 0x230, 0x271, 0x27e, 0x161, 0x27b]) {
                    assert_eq!(x.get::<u8>(at), y.get::<u8>(at), "player {id} at {at:#x}");
                }
                for at in CLOSED_WORDS.into_iter().chain([0x1f2]) {
                    assert_eq!(x.get::<u16>(at), y.get::<u16>(at), "player {id} at {at:#x}");
                }
                assert_eq!(x.terms() & !0x40, y.terms() & !0x40, "player {id}'s terms");
                let left = |p: &Player| i32::from(p.contract() & 0xfff) - year;
                let reach = match left(o).max(0) {
                    0 => 3..=4,
                    1 => 3..=3 + i32::from(o.strength()) / 3,
                    l => l..=l,
                };
                assert!(reach.contains(&left(y)), "player {id}: {} in {reach:?}", left(y));
                assert!(reach.contains(&left(x)), "player {id}: {} in {reach:?}", left(x));
                for p in [x, y] {
                    assert!(i32::from(p.strength()).abs_diff(i32::from(o.strength())) <= 1, "player {id}");
                }
            }
        }
        assert!(compared > 5000, "{compared} players compared");
    }

    /// The played countries' players over the original's pair: closed at
    /// the season's end and opened at the new season's start by the
    /// replica, every player of SeasonEnd364 still at his club in
    /// NewSeason000 stands with his season's counters, his season's form
    /// and last form, his condition and freshness, his reasons, the
    /// retiring bit and the fines as the original's; his count of seasons
    /// too, but for the few whose contract the original renewed
    /// (`FUN_006b3f92`, [`crate::free_agents`], not run here).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_played_countries_players_roll_over_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        let mut random = Random::new(7);
        count_first_seasons(&mut ours);
        close_played(&mut ours, &mut random);
        crate::settlement::open_season(&mut ours, &mut random);
        let (mut compared, mut renewed) = (0, 0);
        for country in crate::opponent::played_nations(&before) {
            for number in 0..before.countries.team_count(usize::from(country)) as u16 {
                let after = squad(&theirs, country, number);
                for id in squad(&before, country, number).into_iter().filter(|id| after.contains(id)) {
                    let (o, x, y) = (before.player(id).unwrap(), ours.player(id).unwrap(), theirs.player(id).unwrap());
                    if o.birthday() != y.birthday() {
                        continue;
                    }
                    compared += 1;
                    for at in OPENED_BYTES.into_iter().chain([0x27b, 0x34d, 0x34f]) {
                        assert_eq!(x.get::<u8>(at), y.get::<u8>(at), "player {id} at {at:#x}");
                    }
                    for at in [0x1e0, 0x1ce, 0x1d0, 0x1d2, 0x1d4, 0x1de] {
                        assert_eq!(x.get::<u16>(at), y.get::<u16>(at), "player {id} at {at:#x}");
                    }
                    assert_eq!(x.flags() & REASONS_ENDED, y.flags() & REASONS_ENDED, "player {id}'s reasons");
                    assert_eq!(x.retiring() & !RETIRING_KEPT, y.retiring() & !RETIRING_KEPT, "player {id}");
                    if x.get::<u8>(SEASONS) != y.get::<u8>(SEASONS) {
                        assert!(y.get::<u8>(SEASONS) <= 2, "player {id}'s seasons");
                        renewed += 1;
                    }
                }
            }
        }
        assert!(compared > 4000, "{compared} players compared");
        assert!(renewed < 10, "{renewed} counts renewed");
    }

    /// The season's end runs the played clubs' staff standing down
    /// ([`close_staff`], `FUN_006b4d51`), over the original's pair and on
    /// the bytes that pair does not show: of SeasonEnd364's played clubs
    /// only team 14 84 has staff, both its men in their last year — the club
    /// lets the co-trainer and the second coach go, and the original's
    /// staff market at the season's opening (`FUN_00409a3f`, built in
    /// [`crate::staff_market`]) draws 261 and 16 to stand in NewSeason000
    /// where these slots stand empty. Set on the same save, a man with
    /// years to serve keeps his id, a year shorter; one at his last year,
    /// and an id outside the tables, leave the club.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_runs_the_staff_down() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        close_played(&mut ours, &mut Random::new(7));
        let (nation, place, co, coach) = {
            let mut found = None;
            for country in crate::opponent::played_nations(&before) {
                for number in 0..before.countries.team_count(usize::from(country)) as u16 {
                    let team = before.team(country, number).unwrap();
                    if team.co_trainer() != 0 {
                        found = Some((country, number, team.co_trainer(), team.second_coach()));
                    }
                }
            }
            found.expect("the kept season's one staffed club")
        };
        for country in crate::opponent::played_nations(&before) {
            for number in 0..before.countries.team_count(usize::from(country)) as u16 {
                let (x, y) = (ours.team(country, number).unwrap(), theirs.team(country, number).unwrap());
                for at in [0xa2, 0xa4] {
                    if (country, number) == (nation, place) {
                        assert_eq!(x.get::<i16>(at), 0, "team {country} {number} +{at:#x} let go");
                        assert_ne!(y.get::<i16>(at), 0, "team {country} {number} +{at:#x} drawn anew");
                        assert_ne!(y.get::<i16>(at), before.team(country, number).unwrap().get::<i16>(at));
                    } else {
                        assert_eq!(x.get::<i16>(at), y.get::<i16>(at), "team {country} {number} +{at:#x}");
                    }
                }
            }
        }
        for (pool, id) in [("0xbe3920", co), ("0xbe17f8", coach)] {
            let name = format!("{pool}[{id}]");
            assert_eq!(before.block(&name).unwrap()[STAFF_YEARS], 1, "{name}'s last year");
            assert_eq!(ours.block(&name).unwrap()[STAFF_YEARS], 0, "{name} served it");
            assert_eq!(theirs.block(&name).unwrap()[STAFF_YEARS], 0, "{name} as the original's");
        }
        assert_eq!(ours.persons[co as usize].bytes()[STAFF_YEARS], 0, "the person kept in step");
        let mut probe = read("SeasonEnd364.an3");
        probe.block_mut(&format!("0xbe3920[{co}]")).unwrap()[STAFF_YEARS] = 3;
        probe.block_mut(&format!("0xbe17f8[{coach}]")).unwrap()[STAFF_YEARS] = 1;
        close_played(&mut probe, &mut Random::new(7));
        let team = probe.team(nation, place).unwrap();
        assert_eq!(team.co_trainer(), co, "the man with years to serve");
        assert_eq!(probe.block(&format!("0xbe3920[{co}]")).unwrap()[STAFF_YEARS], 2, "one year shorter");
        assert_eq!(team.second_coach(), 0, "the man at his last year");
        assert_eq!(probe.block(&format!("0xbe17f8[{coach}]")).unwrap()[STAFF_YEARS], 0);
        let mut probe = read("SeasonEnd364.an3");
        if let Some(team) = probe.team_mut(nation, place) {
            team.set_co_trainer(9000);
            team.set_second_coach(-5);
        }
        close_played(&mut probe, &mut Random::new(7));
        let team = probe.team(nation, place).unwrap();
        assert_eq!((team.co_trainer(), team.second_coach()), (0, 0), "ids outside the tables");
    }

    /// The season's end retires the played clubs' players who said they
    /// would, over the original's pair: every one of SeasonEnd364's stands
    /// in no squad afterwards, his retiring bits gone, his record in the
    /// pool or sent on into the regeneration table — and in the original's
    /// NewSeason000 too, but for the records it has already made new
    /// youth players of (not built). The pool's counts keep its entries.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_retires_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        retire_announced(&mut ours, &mut Random::new(3));
        let ids = |r: &Records, name: &str, first: usize, n: usize| -> Vec<u16> {
            let b = r.block(name).unwrap();
            (0..n).map(|k| u16::from_le_bytes([b[first + 4 * k], b[first + 4 * k + 1]])).filter(|&id| id != 0).collect()
        };
        let kept = |r: &Records| {
            let mut v = ids(r, POOL, POOL_ENTRIES, POOL_SIZE);
            v.extend(ids(r, REGENERATION, 0, 9000));
            v
        };
        let (ours_kept, theirs_kept) = (kept(&ours), kept(&theirs));
        let in_squad = |r: &Records, id: u16| r.teams.iter().any(|t| t.players().contains(&id));
        let mut retired = 0;
        for country in crate::opponent::played_nations(&before) {
            for number in 0..before.countries.team_count(usize::from(country)) as u16 {
                for id in squad(&before, country, number) {
                    let p = before.player(id).unwrap();
                    if p.retiring() & RETIRES == 0 {
                        continue;
                    }
                    retired += 1;
                    assert!(!in_squad(&ours, id), "player {id} retired");
                    assert_eq!(ours.player(id).unwrap().retiring(), 0);
                    assert!(id >= POOLED_BELOW || ours_kept.contains(&id), "player {id} pooled");
                    let reused = theirs.player(id).unwrap().birthday() != p.birthday();
                    assert!(reused || !in_squad(&theirs, id), "the original retires {id}");
                    assert!(reused || theirs_kept.contains(&id), "the original pools {id}");
                }
            }
        }
        assert!(retired > 100, "{retired} retired");
        let b = ours.block(POOL).unwrap();
        for class in 0..CLASSES {
            let held = (0..POOL_SIZE)
                .filter(|&k| {
                    let at = POOL_ENTRIES + 4 * k;
                    u16::from_le_bytes([b[at], b[at + 1]]) != 0 && usize::from(b[at + 2]) == class
                })
                .count() as i16;
            assert_eq!(i16::from_le_bytes([b[2 * class], b[2 * class + 1]]), held, "class {class}'s count");
        }
    }

    /// The notice names the human clubs' leaving men before they go, ten
    /// of a club at most, in its squad's order; the original's legends
    /// stay empty across its season end, and so do the replica's.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_notice_names_the_human_clubs_leaving_men() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        assert_eq!(farewells(&ours), None, "SeasonEnd364's human club loses no man");
        // Twelve of the human club's men say they will go, the last of
        // the squad first.
        let humans = crate::statistics::human_clubs(&ours);
        let (country, number) = humans[0];
        let men = squad(&ours, country.into(), number as u16);
        for &id in men.iter().rev().take(12) {
            let p = ours.player_mut(id).unwrap();
            p.set_retiring(p.retiring() | RETIRES);
        }
        let notice = farewells(&ours).expect("the human club loses men");
        assert_eq!((notice.count, notice.clubs[0]), (1, (country, number)));
        assert_eq!(notice.players[0].to_vec(), men[men.len() - 12..men.len() - 2].to_vec(), "the first ten");
        for k in 0..usize::from(notice.count) {
            let (country, number) = notice.clubs[k];
            assert!(humans.contains(&(country, number)));
            let leaving: Vec<u16> = squad(&ours, country.into(), number as u16)
                .into_iter()
                .filter(|&id| ours.player(id).unwrap().retiring() & RETIRES != 0)
                .take(FAREWELLS_SHOWN)
                .collect();
            let named: Vec<u16> = notice.players[k].iter().copied().filter(|&id| id != 0).collect();
            assert_eq!(named, leaving, "club {country}/{number}");
            assert!(!named.is_empty());
        }
        retire_announced(&mut ours, &mut Random::new(3));
        assert_eq!(farewells(&ours), None, "nobody left to name");
        for legends in ["0x8e0f78", "0x8e1d88"] {
            assert!(theirs.block(legends).unwrap().iter().all(|&b| b == 0), "the original's {legends}");
            assert!(ours.block(legends).unwrap().iter().all(|&b| b == 0), "ours {legends}");
        }
    }

    #[test]
    fn a_career_end_goes_into_the_human_clubs_history() {
        let mut p = player();
        p.set_first_name(11);
        p.set_last_name(22);
        p.set_strength(7);
        p.set_positions([4, 0, 0]);
        let mut extra = crate::records::Extra::new(&vec![0u8; crate::records::Extra::SIZE]).unwrap();
        extra.put::<i16>(0xdde, 100);
        for k in 0..100usize {
            extra.put::<i16>(0xde0 + k * 0x14, 1900 + k as i16);
        }
        let entry = career_end_entry(&p, 2026, 7);
        push_history(&mut extra, entry);
        assert_eq!(extra.get::<i16>(0xdde), 100, "a full history drops its oldest");
        assert_eq!(extra.get::<i16>(0xde0), 1901);
        let e: [u8; 0x14] = extra.get(0xde0 + 99 * 0x14);
        assert_eq!((i16::from_le_bytes([e[0], e[1]]), e[2], e[3]), (2026, 7, CAREER_END));
        assert_eq!((u16::from_le_bytes([e[4], e[5]]), u16::from_le_bytes([e[6], e[7]]), e[0xc], e[0xd]), (11, 22, 7, 4));
    }

    /// The played countries' amateurs and youths over the original's
    /// pair: of the clubs with no reserve team every amateur older than
    /// his strength and 29 is gone from the pool in both, every one of 30
    /// or younger stays in ours, and the youths still at their club stand
    /// with no youth goals, no bits 2 and 3, and the original's supported
    /// flags — one a class at most.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_played_countries_amateurs_and_youths_close_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        let mut random = Random::new(7);
        crate::free_agents::release(&mut ours, &mut random);
        close_played(&mut ours, &mut random);
        let today = crate::free_agents::today(&before).unwrap();
        let (mut gone, mut stayed, mut youths, mut supported) = (0, 0, 0, 0);
        let mut old = [0; 3];
        for country in crate::opponent::played_nations(&before) {
            for number in 0..before.countries.team_count(usize::from(country)) as u16 {
                let [first, reserve] = before.team(country, number).unwrap().linked();
                if first >= 0 {
                    continue;
                }
                let c = country as u8;
                let (x, y) = (crate::youth::pool(&ours, c, number)[1].clone(), crate::youth::pool(&theirs, c, number)[1].clone());
                for id in crate::youth::pool(&before, c, number)[1].clone() {
                    let p = before.player(id).unwrap();
                    let age = crate::statistics::age_on(p, today);
                    if reserve >= 0 || id >= AMATEUR_CHECKED_BELOW {
                        continue;
                    }
                    if age > i32::from(p.strength()) + AMATEUR_YEARS_OVER {
                        assert!(!x.contains(&id) && !y.contains(&id), "amateur {id} of {age} stays");
                        gone += 1;
                    } else if age <= AMATEUR_OLD {
                        assert!(x.contains(&id), "amateur {id} of {age} gone");
                        stayed += 1;
                    } else {
                        old[0] += 1;
                        old[1] += i32::from(!x.contains(&id));
                        old[2] += i32::from(!y.contains(&id));
                    }
                }
                let (now, _) = crate::youth::youths(&theirs, c, number);
                let mut classes = [0; 3];
                for id in crate::youth::youths(&ours, c, number).0.into_iter().filter(|id| now.contains(id)) {
                    let (o, t) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                    youths += 1;
                    assert_eq!(crate::youth::goals(o), 0, "youth {id}");
                    assert_eq!(o.retiring() & !YOUTH_BITS_KEPT, 0, "youth {id}");
                    assert_eq!(o.shown() & crate::youth::SUPPORTED, t.shown() & crate::youth::SUPPORTED, "youth {id}");
                    if o.shown() & crate::youth::SUPPORTED != 0 {
                        supported += 1;
                        classes[crate::youth::class_in(&ours, id, i32::from(ours.globals.start_year()) + 1)] += 1;
                    }
                }
                assert!(classes.iter().all(|&n| n <= 1), "{country}/{number}: {classes:?}");
                assert_eq!(crate::youth::made(&ours, c, number), crate::youth::made(&theirs, c, number), "{country}/{number}");
            }
        }
        // The pair holds no amateur past 30 (they are drawn 20 to 29), so
        // an old one is made: the first of a club's two goes into the
        // pool, the second closes up.
        assert_eq!((gone, old[0]), (0, 0));
        assert!(stayed > 200 && youths > 500 && supported > 0, "{stayed} {youths} {supported}");
        let mut ours = read("SeasonEnd364.an3");
        let (c, number, [a, b]) = crate::opponent::played_nations(&ours)
            .into_iter()
            .flat_map(|c| (0..ours.countries.team_count(usize::from(c)) as u16).map(move |n| (c as u8, n)))
            .find_map(|(c, n)| {
                let linked = ours.team(c.into(), n)?.linked();
                let list = &crate::youth::pool(&ours, c, n)[1];
                (linked == [-1, -1] && list.len() >= 2 && list[1] < AMATEUR_CHECKED_BELOW).then(|| (c, n, [list[0], list[1]]))
            })
            .expect("a club with two amateurs");
        let year = ours.globals.start_year();
        ours.player_mut(a).unwrap().set_birth_year(year - 45);
        ours.player_mut(b).unwrap().set_birth_year(year - 25);
        close_played(&mut ours, &mut random);
        let list = &crate::youth::pool(&ours, c, number)[1];
        assert_eq!(list.first(), Some(&b), "{list:?}");
        assert!(!list.contains(&a));
        let block = ours.block(POOL).unwrap();
        let pooled = |id: u16| (0..POOL_SIZE).any(|k| u16::from_le_bytes([block[POOL_ENTRIES + 4 * k], block[POOL_ENTRIES + 4 * k + 1]]) == id);
        assert!(pooled(a) && !pooled(b));
    }

    /// A new game's first contracts as the original's (the oracle's new
    /// game, its first-turn dump): from the generator as it stood before
    /// `FUN_0065e429` there (trace index 33565), its 9,569 players take
    /// their 19,138 draws in order and every kept country's man the
    /// dump's salary, bonuses and contract; of the country played all but
    /// the 23 whose contract the later walks renewed (a later year).
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE and an installed game from $ANSTOSS3_DIR"]
    fn a_new_game_signs_its_first_contracts_as_the_original() {
        let (Some(oracle), Some(dir)) = (std::env::var_os("ANSTOSS3_ORACLE"), std::env::var_os("ANSTOSS3_DIR")) else {
            eprintln!("no oracle dump of a new game's first turn among the saves: ANSTOSS3_ORACLE or ANSTOSS3_DIR is not set");
            return;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/new-game/first-turn.an3");
        if !path.exists() {
            eprintln!("no oracle dump of a new game's first turn among the saves");
            return;
        }
        let exe = a3_files::exe::Exe::open(&std::path::PathBuf::from(dir).join("anstoss3.exe")).unwrap();
        let rules = crate::season::Rules::load(&exe).unwrap();
        let dump = a3_files::an3::Save::read(&path).unwrap();
        let (mut ours, theirs) = (Records::from_save(dump.clone()).unwrap(), Records::from_save(dump).unwrap());
        assert_eq!(ours.globals.seasons(), 1);
        let mut random = Random::from_state(239_039_057, 876_019_106);
        first_contracts(&mut ours, (&rules.contract, &rules.value), &mut random);
        assert_eq!(random, Random::from_state(13_345_274, 1_134_676_826));
        let played = crate::opponent::played_nations(&ours);
        let (mut players, mut renewed) = (0, 0);
        for country in 1..COUNTRIES {
            for number in 0..ours.countries.team_count(country).max(0) {
                for id in squad(&ours, country as u16, number as u16) {
                    players += 1;
                    let (a, b) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                    let terms = |p: &Player| (p.salary(), p.appearance_bonus(), p.goal_bonus(), p.contract());
                    if terms(a) == terms(b) {
                        continue;
                    }
                    assert!(played.contains(&(country as u16)), "{id} of {country}: {:?} {:?}", terms(a), terms(b));
                    assert!(b.contract() > a.contract(), "{id}: {:?} {:?}", terms(a), terms(b));
                    renewed += 1;
                }
            }
        }
        assert_eq!((players, renewed), (9569, 23));
    }

    /// The season's turn draws once for every club abroad of a country of
    /// no kind, in its countries' order, and empties the clubs it lets go
    /// of: a club abroad and a played country's amateur club given a man
    /// each come out with none (`FUN_00630a83`). Each club abroad given
    /// back keeps the line-up bytes its load laid, the 5-3-2's spots and
    /// the cohesion 200, as the original's NewSeason000 holds them, half
    /// of them still nought on its SeasonEnd364.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_turn_lets_the_clubs_abroad_go_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let pitch = crate::data::Data::load(&dir).unwrap().rules.pitch;
        let keeps = dir.parent().unwrap().join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let mut ours = read("SeasonEnd364.an3");
        let abroad: Vec<(u8, u16)> = (1..COUNTRIES as u8)
            .filter(|&c| ours.countries.kind(usize::from(c)) == 0)
            .flat_map(|c| (0..u16::from(ours.abroad_count(c))).map(move |n| (c, n)))
            .collect();
        assert!(abroad.iter().all(|&(c, n)| ours.abroad_squad(c, n).is_some_and(|s| s.is_empty())));
        let lineups = |r: &Records| (0..0x28).map(|k| r.block(&format!("0x1a28dd8[{k}]")).unwrap()[0x72..0x11c].to_vec()).collect::<Vec<_>>();
        let theirs = lineups(&read("NewSeason000.an3"));
        assert_ne!(lineups(&ours), theirs);
        let (mut random, mut expect) = (Random::new(5), Random::new(5));
        release_unkept(&mut ours, &pitch, &mut random);
        for _ in &abroad {
            expect.below(30);
        }
        assert_eq!(random, expect, "{} clubs abroad", abroad.len());
        assert_eq!(lineups(&ours), theirs);

        let mut ours = read("SeasonEnd364.an3");
        let main = ours.globals.main_country() as u16;
        let amateur = ours.countries.team_count(usize::from(main)) as u16 + 3;
        let (country, number) = abroad[0];
        let men: Vec<u16> = squad(&ours, main, 0).into_iter().take(2).collect();
        ours.set_abroad_squad(country, number, &men[..1]);
        ours.team_mut(main, amateur).unwrap().set_players(&men[1..]);
        crate::amateur_club::release(&mut ours);
        assert_eq!(ours.team(main, amateur).unwrap().players(), &men[1..]);
        release_unkept(&mut ours, &pitch, &mut Random::new(5));
        assert_eq!(ours.abroad_squad(country, number), Some(vec![]));
        assert!(ours.team(main, amateur).unwrap().players().is_empty());
    }
}
