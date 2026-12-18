//! The original's records, as a savegame holds them: players, teams,
//! managers, the globals of the date and the name pool, each a newtype over
//! its bytes. Fields are declared once, at their offsets in the object as the
//! decompile has them; bytes nobody has named yet stay as they are, so a
//! save reads and writes back unchanged.
//!
//! Every object of the original starts with a header of 0x20 bytes, which
//! the save leaves out: a field at +0x1bc of a player sits at 0x19c of its
//! record in the save.

use std::collections::HashMap;
use std::fmt;
use std::io;

use a3_files::an3::{Block, Form, Save};
use a3_files::sav::cp1252;
use chrono::NaiveDate;

/// The header of every object, which the save leaves out.
const HEADER: usize = 0x20;

/// A value in a record: little-endian, as the original keeps it.
pub trait Field: Sized {
    const SIZE: usize;
    fn get(bytes: &[u8]) -> Self;
    fn put(self, bytes: &mut [u8]);
}

macro_rules! numbers {
    ($($ty:ty),*) => {$(
        impl Field for $ty {
            const SIZE: usize = size_of::<$ty>();
            fn get(bytes: &[u8]) -> Self {
                <$ty>::from_le_bytes(bytes[..Self::SIZE].try_into().expect("a field inside its record"))
            }
            fn put(self, bytes: &mut [u8]) {
                bytes[..Self::SIZE].copy_from_slice(&self.to_le_bytes());
            }
        }
    )*};
}
numbers!(u8, i8, u16, i16, u32, i32, i64, f32);

impl<T: Field, const N: usize> Field for [T; N] {
    const SIZE: usize = T::SIZE * N;
    fn get(bytes: &[u8]) -> Self {
        std::array::from_fn(|i| T::get(&bytes[i * T::SIZE..]))
    }
    fn put(self, bytes: &mut [u8]) {
        for (i, value) in self.into_iter().enumerate() {
            value.put(&mut bytes[i * T::SIZE..]);
        }
    }
}

/// Declares a record over its bytes in the save, `SIZE` of them, with a
/// getter and a setter for each field, at its offset from `BASE` — the
/// object's start, for most records 0x20 before the bytes the save holds.
macro_rules! record {
    (
        $(#[$meta:meta])*
        $record:ident, $size:expr, base $base:expr;
        $( $(#[$doc:meta])* $offset:literal => $get:ident, $set:ident: $ty:ty; )*
    ) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq)]
        pub struct $record(Box<[u8]>);

        impl $record {
            /// Its bytes in the save.
            pub const SIZE: usize = $size;
            /// The address its fields are counted from.
            const BASE: usize = $base;

            pub fn new(bytes: &[u8]) -> io::Result<Self> {
                if bytes.len() < Self::SIZE {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("{} bytes for a {} of {}", bytes.len(), stringify!($record), Self::SIZE),
                    ));
                }
                Ok(Self(bytes[..Self::SIZE].into()))
            }

            pub fn bytes(&self) -> &[u8] {
                &self.0
            }

            /// The field of type `T` at `offset`, for fields not declared yet.
            pub fn get<T: Field>(&self, offset: usize) -> T {
                T::get(&self.0[offset - Self::BASE..])
            }

            pub fn put<T: Field>(&mut self, offset: usize, value: T) {
                value.put(&mut self.0[offset - Self::BASE..]);
            }

            $(
                $(#[$doc])*
                pub fn $get(&self) -> $ty {
                    self.get($offset)
                }

                pub fn $set(&mut self, value: $ty) {
                    self.put($offset, value);
                }
            )*
        }

        impl fmt::Debug for $record {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(stringify!($record))
                    $(.field(stringify!($get), &self.$get()))*
                    .finish()
            }
        }
    };
}

/// Text in a record: Windows-1252 up to the first NUL, within `len` bytes.
pub(crate) fn text(bytes: &[u8], len: usize) -> String {
    let bytes = &bytes[..len.min(bytes.len())];
    cp1252(&bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())])
}

/// Writes text into a record's field as Windows-1252, NUL-padded, the
/// last byte kept for the NUL.
pub(crate) fn put_text(field: &mut [u8], name: &str) {
    let bytes: Vec<u8> = name.chars().map(|c| a3_files::bitmap_font::to_cp1252(c).unwrap_or(b'?')).collect();
    let n = bytes.len().min(field.len().saturating_sub(1));
    field[..n].copy_from_slice(&bytes[..n]);
    field[n..].fill(0);
}

/// Players: ids 0 to 17005, 0 none; a thousand to a block of the save.
pub const PLAYERS: usize = 17006;
const PLAYERS_PER_BLOCK: usize = 1000;

record! {
    /// A player (0x354 bytes at `DAT_00c02550` + id × 0x354), filled from the
    /// data files by `FUN_0068c903`.
    Player, 0x354 - HEADER, base HEADER;
    /// The club he plays for next season, if he signed with another: its
    /// league and number (0 none).
    0x14c => next_club, set_next_club: [u8; 2];
    /// His contract: salary in thousands a year, the bonuses for playing
    /// and for a goal in hundreds, a fixed transfer fee in ten thousands.
    0x150 => salary, set_salary: u16;
    0x152 => appearance_bonus, set_appearance_bonus: u16;
    0x154 => goal_bonus, set_goal_bonus: u16;
    0x156 => fixed_fee, set_fixed_fee: u16;
    /// The year the contract runs to, in the low twelve bits.
    0x15c => contract, set_contract: u16;
    /// His goals and his appearances in all his career, by league: the
    /// country's four, then the more countries' (`FUN_00704b05`).
    0x190 => career_goals, set_career_goals: [u16; 8];
    0x1a0 => career_appearances, set_career_appearances: [u16; 8];
    /// The contract's terms: the leagues it holds for (low two bits), on
    /// loan (0x100), not to play in the European cups (0x10), extended
    /// itself (0x80), options for club (0x2000) and player (0x1000), a
    /// regular place (0x4000).
    0x15e => terms, set_terms: u16;
    /// The game's day his red card was given, its suspension's date.
    0x1f2 => sent_off_on, set_sent_off_on: i16;
    /// How many children he has.
    0x1f6 => children, set_children: i16;
    /// Team-mates, by id (0 none): his friends and those he does not like,
    /// his best friend and the one he hates.
    0x1f8 => friends, set_friends: [u16; 3];
    0x1fe => dislikes, set_dislikes: [u16; 3];
    0x204 => best_friend, set_best_friend: u16;
    0x206 => hates, set_hates: u16;
    /// On the pitch: those he does not get on with, and those he
    /// understands blindly.
    0x208 => clashes, set_clashes: [u16; 2];
    0x20c => understands, set_understands: [u16; 2];
    /// How many stations his career has (at most 15); the last one's date
    /// tells how long he has been at the club.
    0x212 => career_count, set_career_count: i16;
    /// Goals for his national team.
    0x214 => international_goals, set_international_goals: u16;
    0x168 => birth_day, set_birth_day: u8;
    0x169 => birth_month, set_birth_month: u8;
    0x16a => birth_year, set_birth_year: u16;
    /// Bits: the fans love him (0x10000) or hate him (0x400).
    0x1b0 => flags, set_flags: u32;
    /// Bits: the nickname is shown (31), ostracised (17), an extra trainer
    /// (13), he smokes (11 — his condition counts five less), has a coach's
    /// licence (7), overweight (5).
    0x1b4 => shown, set_shown: u32;
    /// What he has earned so far.
    0x1b8 => earned, set_earned: i32;
    /// The player's index in the array.
    0x1bc => id, set_id: u16;
    /// Names, as indices into the name pool.
    0x1be => first_name, set_first_name: u16;
    0x1c0 => last_name, set_last_name: u16;
    0x1c2 => nickname, set_nickname: u16;
    /// Abilities he is good and bad at, a bit each.
    0x1c4 => good, set_good: u16;
    0x1c6 => bad, set_bad: u16;
    /// Bits of character and skill.
    0x1c8 => traits, set_traits: [u16; 2];
    /// More bits the market value counts five each for.
    0x1cc => qualities, set_qualities: u16;
    /// Condition and freshness, in hundredths.
    0x1ce => condition, set_condition: i16;
    0x1d0 => freshness, set_freshness: [i16; 3];
    /// His room in the training camp, 0 to 19; below 0 none (the player
    /// object's +0xc9, [`crate::rooms`]).
    0x1d6 => room, set_room: i8;
    /// Set with an injury: the game's day it happened (`FUN_00766b92`).
    0x1d8 => injured_on, set_injured_on: u16;
    /// The injury lasts to this year and day of the year.
    0x1da => injured_to, set_injured_to: [u16; 2];
    /// Not zero: "angeschlagen", knocked about.
    0x1de => knocked, set_knocked: u8;
    /// Matches of the competitions of the kinds 12 to 15 this season: his
    /// internationals.
    0x266 => kind_12_matches, set_kind_12_matches: u8;
    /// A count the season's strength upgrade weighs with the cup goals,
    /// against the first of each strength's two thresholds at 0x876d86
    /// (meaning not traced further).
    0x274 => upgrade_count, set_upgrade_count: u8;
    /// Matchdays he sat out banned this season.
    0x267 => banned_matchdays, set_banned_matchdays: u8;
    /// Bit 7: he ends his career; bit 5: his strength is not known yet
    /// (an amateur's, `CAmateure::FUN_0070699b`).
    0x26f => retiring, set_retiring: u8;
    /// His strong foot (bits 2 and 3: 1 right, 2 left, 3 both), how the
    /// fans see him (low bits: 2 loved, 3 hated), counts as home-grown
    /// (0x10), will not be captain (0x40, from the data files).
    0x282 => manner, set_manner: u8;
    /// Matches played this season: in the league, and in the competitions
    /// of the kinds 3–4, 5–10 and 12–15 (the line-up's object +0x54, +0x59,
    /// +0x5f, +0x61).
    0x253 => league_matches, set_league_matches: u8;
    /// The league matches he stood in — the line-up's object +0xc2,
    /// which its post-match update (`FUN_00744496`) bumps together with
    /// +0x54 exactly while he stood; code 82 weighs it against half the
    /// matchdays played.
    0x276 => matches_stood, set_matches_stood: u8;
    /// Two counts the cohesion takes from the league matches: the first,
    /// those he came on in as a substitute.
    0x254 => league_less, set_league_less: [u8; 2];
    /// Away from the club, with the national team, and for long (a year
    /// and a day of the year each).
    0x1e4 => away_to, set_away_to: [u16; 2];
    0x1e8 => national_to, set_national_to: [u16; 2];
    0x1ec => long_to, set_long_to: [u16; 2];
    /// Bits 13 to 15: he plays with a knock, at 0.9 of his strength
    /// (`FUN_006a144e`).
    0x218 => knocks, set_knocks: u16;
    /// His face: the parts of the portrait.
    0x21a => face, set_face: [u8; 2];
    /// 1 to 12.
    0x21c => strength, set_strength: u8;
    /// What keeps him from taking a bribe: under 85 he takes any amount
    /// (the black cash box's `FUN_004c9863`).
    0x294 => scruples, set_scruples: u8;
    /// The main position, then two side positions, 0 none (1 the keeper).
    0x21d => positions, set_positions: [u8; 3];
    /// His club: its league and number (league 0 none).
    0x220 => club, set_club: [u8; 2];
    /// Talent: 0 huge to 4 none.
    0x222 => talent, set_talent: i8;
    0x223 => shirt, set_shirt: u8;
    /// His nations, the second 0 none.
    0x225 => nation, set_nation: u8;
    0x226 => second_nation, set_second_nation: u8;
    /// The kind of his injury or illness (from 70 an illness).
    0x228 => injury_kind, set_injury_kind: u8;
    /// Matches suspended in the low six bits; bit 7: for how long is not
    /// known yet.
    0x229 => suspension, set_suspension: u8;
    /// Weeks of a ban in the league (`FUN_0070304f`).
    0x22a => banned_weeks, set_banned_weeks: u8;
    /// Cards this season — yellow, red, yellow-red — and suspensions: in
    /// the league (matches in the low five bits of the first byte, not known
    /// yet bit 7; the second's bit 7 red, bits 5 and 6 others), the cup (bit
    /// 7 red, 6 yellow-red, else yellow) and the European cups (weeks, the
    /// low five bits).
    0x22c => league_cards, set_league_cards: [u8; 3];
    0x22f => league_ban, set_league_ban: [u8; 2];
    0x231 => cup_cards, set_cup_cards: [u8; 3];
    0x234 => cup_ban, set_cup_ban: u8;
    0x235 => europe_cards, set_europe_cards: [u8; 3];
    0x238 => europe_ban, set_europe_ban: u8;
    /// The national matches' yellows this season, and the matches a
    /// straight red in one bans him (the object's +0x3c and +0x3d), both
    /// booked at the qualifier's end (`FUN_006b8521`).
    0x23a => national_yellows, set_national_yellows: u8;
    0x23b => national_red_ban, set_national_red_ban: u8;
    /// Goals this season: in the league, the cup, the European cups; and in
    /// all his career in the cup and the European cups.
    0x23c => goals, set_goals: [u8; 3];
    0x23f => career_cup_goals, set_career_cup_goals: u8;
    0x240 => career_europe_goals, set_career_europe_goals: u8;
    /// This season: own goals, assists, goals coming on as a substitute.
    0x246 => own_goals, set_own_goals: u8;
    0x247 => assists, set_assists: u8;
    0x248 => joker_goals, set_joker_goals: u8;
    /// His goals this season by kind: from a penalty, a free kick, from
    /// distance, with the head, and a fifth the lists never name.
    0x241 => goal_kinds, set_goal_kinds: [u8; 5];
    /// His goals and assists in the last match.
    0x249 => last_goals, set_last_goals: u8;
    0x24a => last_assists, set_last_assists: u8;
    /// Penalties and free kicks this season: taken, and scored.
    0x24b => penalties, set_penalties: [u8; 2];
    /// His chances this season, and his goals at home.
    0x251 => chances, set_chances: u8;
    0x252 => home_goals, set_home_goals: u8;
    0x24d => free_kicks, set_free_kicks: [u8; 2];
    /// The foe keeper's big chance counts: saved when a big chance went
    /// wide, conceded when it went in — the defending line-up's first
    /// man takes the big chance both ways (`FUN_00741038` at the miss,
    /// `FUN_00740fb6` at the goal, live bytes +0x50/+0x51). No screen
    /// names either byte.
    0x24f => saves, set_saves: u8;
    0x250 => conceded, set_conceded: u8;
    /// Appearances in all his career: in the cups, in the European cups.
    0x25f => career_cup_appearances, set_career_cup_appearances: [u8; 5];
    0x265 => career_europe_appearances, set_career_europe_appearances: u8;
    /// Times in the team of the day this season.
    0x268 => of_the_day, set_of_the_day: u8;
    /// Why he is away from the club, in the low four bits; bit 4 marks him
    /// on the line-up list (its status icon 6).
    0x26b => away_kind, set_away_kind: u8;
    /// A doping ban: its kind in the low two bits, how far it has got in
    /// bits 2 and 3.
    0x26d => doping, set_doping: u8;
    /// Bit 7: the long absence's length is not known yet.
    0x26e => long_unknown, set_long_unknown: u8;
    /// Bits a match sets (meaning not traced): a player with none of them
    /// takes heart from being cheered up.
    0x25b => match_bits, set_match_bits: u8;
    /// His grade in the last match, twice it, in the low four bits.
    0x273 => grade, set_grade: u8;
    /// A count the scorer's own counters `FUN_00740aad` lift before any
    /// gate — once for every shot that named its man, goals and the wide
    /// or saved ones alike, own goals and name-less shots aside (meaning
    /// not traced).
    0x277 => scorer_marks, set_scorer_marks: u8;
    /// His partner: her kind in the low two bits (0 none, girlfriend,
    /// fiancée, wife), how they stand in bits 2 to 4.
    0x27e => partner, set_partner: u8;
    /// Problems: gambled away at the president's (low two bits), with the
    /// language (bits 2 and 3).
    0x27f => problems, set_problems: u8;
    /// His standing with the school, bits 3 and 4 (`FUN_00706523`): 0 at
    /// school, 1 with a teacher who hates football, 2 with one who backs
    /// him, 3 the school done (`FUN_007064f6`); only 1 and 2 are set, by
    /// `FUN_0070654a` in the schoolboy's news.
    0x280 => school, set_school: u8;
    /// Names, from the first names of the nation at +0x286: his partner's,
    /// an affair's, his children's.
    0x283 => partner_name, set_partner_name: u8;
    0x284 => affair_name, set_affair_name: u8;
    0x286 => names_nation, set_names_nation: u8;
    0x288 => children_names, set_children_names: [u8; 5];
    /// His hobby, 0 none.
    0x28d => hobby, set_hobby: u8;
    /// His contentment with the trainer, the team, the club, the press, his
    /// private life, his distractions and his offers (100 middling).
    0x28f => contentment, set_contentment: [u8; 7];
    /// As a club's player: championships, cups, Champions League, Europa
    /// League, player of the year, Europe's footballer of the year, top
    /// scorer, goals of the month, goal of the year, team of the day and of
    /// the year, yellow-red and red cards, other punishments.
    0x299 => honours, set_honours: [u8; 14];
    /// European championships won (low four bits) and world cups.
    0x2a7 => titles, set_titles: u8;
    /// His form, week by week: how many weeks so far (from 26 counted round
    /// again) and a ring of the last 26.
    0x2a8 => form_weeks, set_form_weeks: u8;
    /// Goals season by season (bit 7: the season counts) and his strength
    /// by half-season, a nibble each (0 none yet).
    0x2a9 => season_goals, set_season_goals: [u8; 20];
    0x2bd => development, set_development: [u8; 20];
    0x2d1 => form_ring, set_form_ring: [u8; 26];
    /// Each league matchday of the season: his goals (high nibble) and
    /// assists, and how he played — bits 6 and 7 played, came on, went off;
    /// bits 2 to 5 his grade; the low two his card (yellow, yellow-red,
    /// red).
    0x2eb => matchday_goals, set_matchday_goals: [u8; 46];
    0x319 => matchdays, set_matchdays: [u8; 46];
    /// Bit 5: the automatic line-ups always pick him; bit 4: never.
    0x271 => picks, set_picks: u8;
    /// Sick visits: how many in the top two bits (up to 3), the days he
    /// has been out unvisited in the low six.
    0x270 => visits, set_visits: u8;
    /// His form this season, week by week: the sum and how many weeks
    /// (`FUN_006ff257`'s "DForm"; the season sets it to his form and 1).
    0x1e0 => season_form, set_season_form: i16;
    0x27b => season_form_weeks, set_season_form_weeks: u8;
    /// 100 is neither happy nor unhappy.
    0x296 => morale, set_morale: u8;
    /// What he did wrong: bit 3 + k an offence of level k (1 to 4) this
    /// week, the low four bits last week's; and how often of each level, two
    /// bits each from the lowest.
    0x297 => offences, set_offences: u8;
    0x298 => offence_counts, set_offence_counts: u8;
    /// How hard he trains ([`crate::individual`]): 0 out, 1 building up
    /// (the line-up list's dumbbell) … 4 hard.
    0x34c => intensity, set_intensity: u8;
    /// His favourite ability, for his first individual training: its
    /// number from 1 in the low five bits, how far he got above.
    0x34b => favourite, set_favourite: u8;
    /// The minutes he played in the last match.
    0x25c => minutes, set_minutes: u8;
    /// The form the line-up showed last, for its trend.
    0x34d => last_form, set_last_form: u8;
    /// His league matches in a row (`FUN_00705bc6`).
    0x34e => matches_in_a_row, set_matches_in_a_row: u8;
    /// Bit k: he was punished for an offence of level k this week.
    0x34f => fined, set_fined: u8;
    0x353 => mood, set_mood: i8;
}

/// A player's career: stations of 0x14 bytes, the date first (u8 day, u8
/// month, u16 year).
const CAREER_AT: usize = 0x20;
const CAREER_STATION: usize = 0x14;

impl Player {
    /// When his last station began: the day he came to his club.
    pub fn joined(&self) -> Option<(u8, u8, u16)> {
        let count = usize::try_from(self.career_count()).ok().filter(|&n| n > 0)?;
        let at = CAREER_AT + (count - 1) * CAREER_STATION;
        Some((self.get(at), self.get(at + 1), self.get(at + 2)))
    }

    pub fn birthday(&self) -> Option<NaiveDate> {
        let (day, month, year) = (self.birth_day(), self.birth_month(), self.birth_year());
        NaiveDate::from_ymd_opt(year.into(), month.into(), day.into())
    }
}

/// Teams: the clubs of every country, a country's from `first_team`.
pub const TEAMS: usize = 0x1ec;
const TEAM_AT: u32 = 0x1a72ff8;
/// The most players a team lists.
const SQUAD_MOST: usize = 50;

record! {
    /// A club's team (0x990 bytes at `DAT_01a72ff8` + index × 0x990), from
    /// which the game fills its club objects (`FUN_0063b75a`).
    Team, 0x990 - HEADER, base HEADER;
    /// The co-trainer, 0 none (the club object's +0x84).
    0xa2 => co_trainer, set_co_trainer: i16;
    /// The second coach, 0 none (the club object's +0x86, a person of
    /// `0xbe17f8` up to 100).
    0xa4 => second_coach, set_second_coach: i16;
    /// The computer club's staff, by person ([`Person`]): a manager who is
    /// also trainer, a trainer, a manager (the club object's +0x7e …).
    0x9c => staff, set_staff: [u16; 3];
    /// The human managers, by number from 1: the trainer, the manager.
    0xa8 => humans, set_humans: [u8; 2];
    /// League wins, draws and defeats this season.
    0xd4 => record, set_record: [u8; 3];
    /// League goals scored and conceded this season (club +0xca, +0xcb).
    0xea => goals, set_goals: [u8; 2];
    /// The minutes since its last goal and since the last one against
    /// (`FUN_006f8f44`), which the club tables list.
    0x108 => since_scored, set_since_scored: i16;
    0x10a => since_conceded, set_since_conceded: i16;
    /// The squad's strength as last stored (club +0x9c, `FUN_006a10a0`).
    0xc0 => squad_strength, set_squad_strength: i16;
    /// What the board is like (`FUN_007309a3`), 0 to 5.
    0x123 => board, set_board: u8;
    /// The article its name takes in the club phrases, 0 to 3, any other
    /// the fifth's (`FUN_0063e6d1`).
    0x126 => article, set_article: u8;
    /// Its place among its league's teams, and in the table.
    0x12f => league_place, set_league_place: u8;
    0x132 => table_place, set_table_place: u8;
    /// Home games this season with a gate, and the gates; the away count in
    /// the byte behind it, the away gates in [`Extra`].
    0x260 => home_games, set_home_games: u8;
    0x264 => gates, set_gates: [i32; 23];
    0x261 => away_games, set_away_games: u8;
    /// What the club plans its spectators at (the club object's +0x120).
    0x398 => planned, set_planned: i32;
    /// A human club's manager: his slot and one, whose extra data the club
    /// has ([`Extra`]); 0 none.
    0xb5 => human, set_human: u8;
    /// What the team counts for in goal, defence, midfield and attack, in
    /// tenths, as the game last reckoned it (the club object's +0x94 …
    /// +0x9a): the line-up's comparison shows the opponent's.
    0xb8 => strengths, set_strengths: [i16; 4];
    /// Where the club lies on its country's map, as the match announcement
    /// marks it (the club object's +0x11da, +0x11dc; `FUN_0063b75a`).
    0x30e => map_at, set_map_at: [i16; 2];
    0x112 => player_count, set_player_count: u16;
    /// Its number among its country's teams.
    0x129 => number, set_number: u8;
    /// The country: a nation code.
    0x12d => country, set_country: u8;
    /// Its league's level, 0 the first.
    0x12e => level, set_level: u8;
    /// The club's class, 0 the biggest: the enquiries weigh their answer
    /// by it (the club object's +0x113, `FUN_006a61e5`'s table).
    0x13c => class, set_class: u8;
    /// A manager signed with this club for next season: minus his number,
    /// 0 none (the club object's +0x8c, which also names a human manager
    /// while one manages the club).
    0xae => engaged, set_engaged: i16;
    /// The team's mood ("Stimmung"), 0 to 200 (`FUN_007147ce`).
    0xc4 => mood, set_mood: u8;
    /// Its tactics ([`crate::tactics`]; the club object's +0xa0, +0xa8 …
    /// +0xac): the offside trap's strength, how it plays, its effort and
    /// hardness, the flags; and its passing, which the game keeps here
    /// only.
    0xc6 => offside, set_offside: u8;
    /// What the team can of pressing and of beating the offside trap, 0
    /// to 5, and of set pieces: free kicks in bits 0–2, corners 3–5,
    /// throw-ins 6–8, dirty tricks 12–14 (the club object's +0x9f, +0xa1,
    /// +0xa2; TRAINING-KURZ.md).
    0xc5 => pressing, set_pressing: u8;
    /// The individual training's four buttons, two bits each
    /// ([`crate::individual::state`]).
    0xcf => intensity_states, set_intensity_states: u8;
    0xc7 => anti_offside, set_anti_offside: u8;
    0xc8 => set_pieces, set_set_pieces: u16;
    /// A sixth tactic level 0 to 5, of no known name (the club
    /// object's +0xa5; see `crate::settlement`, and the week's bulk
    /// training in `crate::computer_training`, which teaches it with
    /// the tricks).
    0xcb => tactic_extra, set_tactic_extra: u8;
    /// The side's strength on the day its last match's kick-off reckoned
    /// (the club object's +0xdf2, `FUN_006f6fc7`), which the results'
    /// moods and respect weigh.
    0x304 => day_strength, set_day_strength: i16;
    /// Before the next match: bit 0x800 a training camp, bit 0x1000 a
    /// team meeting (the club object's +0xdf8).
    0x308 => training_flags, set_training_flags: u32;
    /// What watching players costs the club, 10,000 a player on its
    /// observation list (the club object's +0x27c): how much it knows of
    /// its opponents.
    0x4f4 => observation_cost, set_observation_cost: i32;
    /// What the bank's credit limit grows with, 0 to 8: the less, the more
    /// (the club object's +0xec; BILANZ.md).
    0x11c => credit_class, set_credit_class: u8;
    /// The overdraft the bank allows, in 100.000s (the club object's +0x4f0).
    0x768 => overdraft, set_overdraft: i16;
    /// The interest the bank's weeks ran up since the quarter booked it,
    /// in tenths of the true sum (the club object's +0x4f4,
    /// [`crate::bank_week`]).
    0x76c => bank_interest, set_bank_interest: i32;
    /// Bit 0: the club went to the stock market, an AG (`FUN_0069d71d`).
    0x924 => legal_form, set_legal_form: u8;
    /// Bit 7: only call money for its deposits (the club object's +0x101).
    0x12b => standing, set_standing: u8;
    0xcc => style, set_style: u8;
    0xcd => effort, set_effort: u8;
    0xce => hardness, set_hardness: u8;
    0xd0 => tactic_flags, set_tactic_flags: u16;
    0xd2 => passing, set_passing: u16;
    /// Its next match (the club object's +0xb46 …): the opponent's country,
    /// 0 none, and number there; where it is played, 0 or less at home; its
    /// kind (2 the league, 3 and 4 the cup, 5 to 10 the European cups); and
    /// its referee, 0 none.
    0x250 => next_day, set_next_day: i16;
    0x252 => next_country, set_next_country: u8;
    0x254 => next_number, set_next_number: i16;
    0x256 => next_venue, set_next_venue: i16;
    0x258 => next_kind, set_next_kind: u8;
    /// A cup match's round (the club object's +0xb4d).
    0x259 => next_round, set_next_round: u8;
    0x25a => referee, set_referee: i16;
    /// How the public sees the club, kept between 10 and 50, 30 at first
    /// (the club object's +0x10f; the popularity page reads it).
    0x138 => public_image, set_public_image: u8;
    /// How the association rates the club's conduct: bits 0 to 4 count
    /// the steps down from "ausgezeichnet", bits `0x20` and `0x40` pull
    /// it one further (the club object's +0x102).
    0x12c => association, set_association: u8;
    /// This season: bonuses paid the first team, fines taken from players.
    0x500 => bonuses_paid, set_bonuses_paid: i32;
    0x504 => fines, set_fines: i32;
    /// Penalties this season in competitive matches: awarded, scored; and
    /// direct free kicks: taken, scored (the club object's +0xdea … +0xdee).
    0x332 => penalties, set_penalties: [u8; 2];
    0x334 => free_kicks, set_free_kicks: [u16; 2];
    /// The team's bonuses: 0 full, 1 half, 2 none.
    0x830 => bonus_cut, set_bonus_cut: i16;
    /// What the manager has done to the team's will to win, -200 to 200
    /// (`FUN_0069efe8`).
    0x95a => will_to_win, set_will_to_win: i16;
    /// The club it is one with, by number (or, if the first is below 0,
    /// the second): a club and its amateurs.
    0x872 => linked, set_linked: [i8; 2];
    /// Player ids of the eleven and the bench, 0 an empty place.
    0x148 => lineup, set_lineup: [u16; 11];
    0x15e => bench, set_bench: [u16; 7];
    0x1ee => cohesion, set_cohesion: u8;
    /// The formation, 0 the 5-3-2.
    0x1f0 => formation, set_formation: u8;
    /// Where the eleven stand, in pitch pixels: the formation's spots, or
    /// where the manager moved a box (the club object's +0xae6).
    0x194 => spots, set_spots: [[i16; 2]; 11];
    /// Man-marking ([`crate::marking`]; the club object's +0xabe, +0xad2):
    /// the ids of up to ten of the eleven, and of the opponent's players
    /// each marks.
    0x16c => markers, set_markers: [u16; 10];
    0x180 => marked, set_marked: [u16; 10];
    /// Where each of the eleven acts, in pitch pixels from his spot: left,
    /// up, right, down (the club object's +0xb12).
    0x1c0 => areas, set_areas: [[u8; 4]; 11];
    /// The player who goes forward at set pieces, by id, 0 none (the club
    /// object's +0xb3e).
    0x1ec => set_piece, set_set_piece: u16;
    /// The respect the team is held in, 0 to 200 (the club object's +0x92).
    0xb6 => respect, set_respect: i16;
    /// The shareholders' last vote, in percent of the club's shares: for,
    /// and against (the club object's +0x90, +0x91; `FUN_00406baf`).
    0xb2 => votes, set_votes: [u8; 2];
    /// The team's will to win as it stands, before the manager's part,
    /// [`Team::will_to_win`] (`FUN_0069ee6d`).
    0x958 => will_base, set_will_base: i16;
    /// Season tickets: the target the preseason sells towards, and how many
    /// are sold (the club object's +0x124 and +0x498; the target stands
    /// right behind the plan of attendance at +0x398, like the club's pair
    /// at +0x120 and +0x124).
    0x39c => ticket_target, set_ticket_target: i32;
    0x710 => tickets, set_tickets: i32;
}

/// Where a team lists its players.
const SQUAD: usize = 0x1f2;
/// Where its name is, and how long it may be.
const TEAM_NAME: (usize, usize) = (0x20, 0x7c);
const SHORT_NAME: usize = 0x34;
/// The most a team's will to win may be.
const WILL_MOST: i16 = 200;

impl Team {
    pub fn name(&self) -> String {
        text(&self.0[TEAM_NAME.0 - HEADER..], TEAM_NAME.1)
    }

    /// Its short name, "FSV" (+0x34), as `strcpy` takes it: to its end.
    pub fn short_name(&self) -> String {
        text(&self.0[SHORT_NAME - HEADER..], TEAM_NAME.1)
    }

    /// The team's will to win, 0 to 200 (`FUN_0069ee6d`).
    pub fn will(&self) -> i16 {
        self.will_base().wrapping_add(self.will_to_win()).clamp(0, WILL_MOST)
    }

    /// The ids of its players.
    pub fn players(&self) -> Vec<u16> {
        let count = usize::from(self.player_count()).min(SQUAD_MOST);
        (0..count).map(|i| self.get(SQUAD + 2 * i)).collect()
    }

    /// Lists its players, as many as it can.
    pub fn set_players(&mut self, ids: &[u16]) {
        let ids = &ids[..ids.len().min(SQUAD_MOST)];
        for (i, &id) in ids.iter().enumerate() {
            self.put(SQUAD + 2 * i, id);
        }
        self.set_player_count(ids.len() as u16);
    }
}

/// What a human club keeps besides its team record, one for each human
/// slot (0x2940 bytes at `DAT_00a58078` + slot × 0x2940; `FUN_0063b75a`
/// copies parts into the club object).
const EXTRA_AT: u32 = 0xa58078;

record! {
    /// A human club's extra data.
    Extra, 0x2940 - HEADER, base HEADER;
    /// Training sessions of four kinds so far, which cohesion counts (the
    /// club object's +0xcf0, +0xcfe, +0xd18, +0xd1a: the kinds 13, 20, 33
    /// and 34 of `FUN_00749508`).
    0x356 => sessions_13, set_sessions_13: i16;
    /// The training plan: three sessions a day for six weeks, a unit each
    /// ([`crate::training`]; the club object's +0xc0a).
    0x270 => plan, set_plan: [u8; 126];
    0x364 => sessions_20, set_sessions_20: i16;
    0x37e => sessions_33, set_sessions_33: i16;
    0x380 => sessions_34, set_sessions_34: i16;
    /// Who takes the set pieces and who is captain: six lists of player
    /// ids in the manager's order, a 0 ending each — penalties, free kicks
    /// crossed, free kicks shot, corners from the left, from the right, the
    /// captain ([`crate::duties`]).
    0xcc => duty_lists, set_duty_lists: [[u16; 35]; 6];
    /// A count cohesion takes twice (`FUN_0069d5a7`; meaning not traced).
    0x2564 => together, set_together: i16;
    /// The speech the team meeting before the match chose, 1 to 54, 0
    /// none (the club object's +0x11e2, [`crate::team_meeting`]).
    0x2566 => meeting_speech, set_meeting_speech: i16;
    /// The club object's +0x11e4, the first word of
    /// [`crate::news`]'s rising pair (meaning beyond that untraced); less
    /// [`Self::rising_prev`] it feeds the team meeting's news case
    /// ([`crate::team_meeting::take_effect`]).
    0x2568 => rising, set_rising: i16;
    /// The club object's +0x11e6, the rising pair's other word.
    0x256a => rising_prev, set_rising_prev: i16;
    /// The team meeting's margin case reads this short (the club object's
    /// +0x11e8; meaning otherwise untraced).
    0x256c => meeting_margin, set_meeting_margin: i16;
    /// The club object's +0x11ea, first of a word pair (meaning otherwise
    /// untraced); less [`Self::meeting_hopes_prev`] it feeds the team
    /// meeting's hopes case.
    0x256e => meeting_hopes, set_meeting_hopes: i16;
    /// The club object's +0x11ec, the hopes pair's other word.
    0x2570 => meeting_hopes_prev, set_meeting_hopes_prev: i16;
    /// How many kick-offs each speech 1 to 54 still stands for, one short
    /// per speech (the club object's +0x11ee on, 55 shorts;
    /// [`crate::team_meeting::take_effect`] takes one off per try).
    0x2572 => meeting_uses, set_meeting_uses: [i16; 55];
    /// The tactics' players, by id (0 none): one to spare, one to collect a
    /// yellow card, the opponent's to foul and to provoke; and the special
    /// win bonus ([`crate::tactics`]).
    0x38a => picks, set_picks: [u16; 4];
    0x394 => special_bonus, set_special_bonus: i32;
    /// The gates of the manager's club's away games, the opposing fans'
    /// gates there, and the incomes of its home games, one per game as they
    /// came. The Statistics' Gegnerische Fans, Auswärtsauslastung and
    /// Einnahmen pages read them (`CArchivTabControl`).
    0x398 => away_gates, set_away_gates: [i32; 23];
    0x3f4 => fan_gates, set_fan_gates: [i32; 23];
    0x450 => home_incomes, set_home_incomes: [i32; 23];
    /// How many past seasons are kept below; the Zuschauer- and
    /// Dauerkartenentwicklung pages count from it ([`Extra::history`]).
    0x23fc => history_count, set_history_count: i16;
    /// How many weeks of cash the Kassenstand page draws, the values
    /// below ([`Extra::cash_weeks`], `FUN_00633bb5`).
    0x2264 => cash_count, set_cash_count: i16;
    /// How many weeks of merchandise turnover the Fanartikelumsatz page
    /// draws ([`Extra::merch_weeks`], `FUN_00633e08`).
    0x2330 => merch_count, set_merch_count: i16;
    /// The line-up's special settings (`CMannaufSpezial`): bit 1 the
    /// co-trainer lines the team up before a match in a system of his
    /// choosing, bit 2 in the one it stands in.
    0x2824 => line_up_flags, set_line_up_flags: u16;
    /// What the co-trainer trains when he plans a week: days, units and
    /// each focus' units ([`crate::training::CoTraining`]); bit 0 of the
    /// flags above lets him plan every week.
    0x2826 => co_training_days, set_co_training_days: i16;
    0x2828 => co_training_units, set_co_training_units: i16;
    0x282a => co_training_focus, set_co_training_focus: [u8; 9];
    /// The player the detective watches (0 nobody).
    0x2834 => detective, set_detective: u16;
    /// The training units given this season, last week and so far this
    /// week, by unit, a free session counting as unit 11 (the club
    /// object's +0xcd6, +0xcaf and +0xc88, copied with the plan;
    /// `FUN_00749508` counts them, `FUN_0074e870` moves this week's to
    /// last week's as a week begins); the four session counts above are
    /// four of the first.
    0x33c => season_units, set_season_units: [i16; 39];
    0x315 => week_units, set_week_units: [u8; 39];
    0x2ee => units_this_week, set_units_this_week: [u8; 39];
    /// How many weeks of the team's fitness are kept
    /// ([`Extra::fitness_weeks`]).
    0xb90 => fitness_count, set_fitness_count: i16;
    /// How many past seasons' balances are kept ([`Extra::balances`]).
    0x1e48 => balance_count, set_balance_count: i16;
    /// How many past seasons' transfer balances are kept
    /// ([`Extra::transfers`]).
    0x202c => transfer_count, set_transfer_count: i16;
    /// The men of the club's last match the interview names (`DAT_00a58920`:
    /// `FUN_0069fbee` reads them, `FUN_0069fc6e` writes them; -1 more than
    /// one): the worst, its own scorer of a penalty, the keeper, the foe's
    /// one scorer, its first man booked, its one man in state ten, the
    /// best, and its last man booked for a hard foul
    /// ([`crate::interview`]). The pre-match walk empties them.
    0x8a8 => match_men, set_match_men: [i16; 8];
    /// The player sold this week above `DAT_00a3b308`, and his strength
    /// (`FUN_0069fd5a`; the week's end clears them).
    0x293a => big_sale, set_big_sale: [u16; 2];
}

/// One past season as the Saisonbilanzen page lists it (0x18 bytes): its
/// start year, the league's class from 0, the place — bit 0x80 the
/// interim gap's star — points, goals scored and conceded, the team's
/// strength and the season's result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeasonBalance {
    pub year: i16,
    pub league: u8,
    pub place: u8,
    pub points: u8,
    pub goals: [u8; 2],
    pub strength: i16,
    pub result: i32,
}

/// One past season as the development pages draw it: the sum of the home
/// gates, what the club planned its spectators at and the season tickets'
/// target — the club object's +0x120 and +0x124 — and the league's level
/// (`FUN_0063410d` appends one at the season's end).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeasonHistory {
    pub gates: i32,
    pub planned: i32,
    pub tickets: i32,
    pub level: u8,
}

impl Extra {
    /// The past seasons (`FUN_00634041` copies them out): at most twenty,
    /// sixteen bytes each from +0x2400, the oldest shifted away by
    /// `FUN_0063410d` when they fill up.
    pub fn history(&self) -> Vec<SeasonHistory> {
        (0..self.history_count().clamp(0, 20) as usize)
            .map(|k| SeasonHistory {
                gates: self.get(0x2400 + k * 0x10),
                planned: self.get(0x2404 + k * 0x10),
                tickets: self.get(0x2408 + k * 0x10),
                level: self.get(0x240d + k * 0x10),
            })
            .collect()
    }

    /// The past seasons' balances (`FUN_00633447` copies them out): at
    /// most twenty, 0x18 bytes each from +0x1e4c, the oldest first.
    pub fn balances(&self) -> Vec<SeasonBalance> {
        (0..self.balance_count().clamp(0, 20) as usize)
            .map(|k| 0x1e4c + k * 0x18)
            .map(|r| SeasonBalance {
                year: self.get(r),
                league: self.get(r + 2),
                place: self.get(r + 3),
                points: self.get(r + 4),
                goals: self.get(r + 5),
                strength: self.get(r + 8),
                result: self.get(r + 0xc),
            })
            .collect()
    }

    /// The team's fitness week by week (`FUN_00632833` copies them out):
    /// at most fifty records of seven bytes from +0xb92, of which the
    /// training statistics draw bytes 3, 4 and 6 as their curves.
    pub fn fitness_weeks(&self) -> Vec<[u8; 7]> {
        (0..self.fitness_count().clamp(0, 50) as usize)
            .map(|k| self.get(0xb92 + k * 7))
            .collect()
    }

    /// The past seasons' transfer balances (`FUN_006336c7`): at most
    /// twenty from +0x2030, the start year and the net, the oldest first.
    pub fn transfers(&self) -> Vec<(i16, i32)> {
        (0..self.transfer_count().clamp(0, 20) as usize)
            .map(|k| (self.get(0x2030 + k * 8), self.get(0x2034 + k * 8)))
            .collect()
    }

    /// The past seasons' sponsor money (`FUN_0063393e`): at most fifty
    /// from +0x20d4 after their count at +0x20d0, the start year and the
    /// money, the oldest first.
    pub fn sponsors(&self) -> Vec<(i16, i32)> {
        (0..self.get::<i16>(0x20d0).clamp(0, 50) as usize)
            .map(|k| (self.get(0x20d4 + k * 8), self.get(0x20d8 + k * 8)))
            .collect()
    }

    /// The cash standing at each week's end (`FUN_00633bb5`): up to
    /// fifty i32 from +0x2268, the Kassenstand page's curve.
    pub fn cash_weeks(&self) -> Vec<i32> {
        (0..self.cash_count().clamp(0, 50) as usize)
            .map(|k| self.get(0x2268 + k * 4))
            .collect()
    }

    /// The merchandise turnover of each week (`FUN_00633e08`): up to
    /// fifty i32 from +0x2334, the Fanartikelumsatz page's curve.
    pub fn merch_weeks(&self) -> Vec<i32> {
        (0..self.merch_count().clamp(0, 50) as usize)
            .map(|k| self.get(0x2334 + k * 4))
            .collect()
    }

    /// Appends the season just settled to the past seasons' balances
    /// (`FUN_00633539`): behind the count when there is room, and when the
    /// twenty are full the nineteen newer rows slide a place down and the
    /// new one takes the last. The row's last eight bytes the original
    /// never writes, and so leaves standing.
    pub fn add_balance(&mut self, row: SeasonBalance) {
        let at = self.make_room(0x1e48, 0x1e4c, 0x18, 20);
        self.put(at, row.year);
        self.put(at + 2, row.league);
        self.put(at + 3, row.place);
        self.put(at + 4, row.points);
        self.put(at + 5, row.goals);
        self.put(at + 8, row.strength);
        self.put(at + 0xc, row.result);
    }

    /// Appends the season just settled to the past transfer balances
    /// (`FUN_006337b9`): the start year and the net, the same way as the
    /// twenty balances fill up.
    pub fn add_transfer(&mut self, year: i16, net: i32) {
        let at = self.make_room(0x202c, 0x2030, 8, 20);
        self.put(at, year);
        self.put(at + 4, net);
    }

    /// Appends the season just settled to the past seasons' sponsor money
    /// (`FUN_00633a30`); the list holds fifty, twice as many as the others.
    pub fn add_sponsor(&mut self, year: i16, money: i32) {
        let at = self.make_room(0x20d0, 0x20d4, 8, 50);
        self.put(at, year);
        self.put(at + 4, money);
    }

    /// Appends the season just closed to the past seasons the development
    /// pages draw (`FUN_0063410d`), the row its caller hands in: the gates,
    /// the planned attendance, the season tickets' target, and the league's level
    /// from no class above the second. The caller also puts a one at the
    /// row's +0xc, which no page reads.
    pub fn add_history(&mut self, row: SeasonHistory) {
        let at = self.make_room(0x23fc, 0x2400, 0x10, 20);
        self.put(at, row.gates);
        self.put(at + 4, row.planned);
        self.put(at + 8, row.tickets);
        self.put(at + 0xc, 1u8);
        self.put(at + 0xd, row.level);
    }

    /// Where a season's row goes: the count at `count` rises, and where the
    /// `most` rows already stand the oldest makes room by the rest sliding
    /// down onto its place — the original's `memmove` over all of them at
    /// once.
    /// Appends a figure to the Kassenstand page's curve ([`Extra::cash_weeks`],
    /// `FUN_00633c9b`): behind the count while there is room, and when the
    /// fifty are full the older slide a place down for it.
    pub fn add_cash_week(&mut self, cash: i32) {
        let at = self.make_room(0x2264, 0x2268, 4, 50);
        self.put(at, cash);
    }

    fn make_room(&mut self, count: usize, rows: usize, width: usize, most: usize) -> usize {
        let mut held = self.get::<i16>(count).clamp(0, most as i16) as usize;
        if held == most {
            let from = rows - Self::BASE + width;
            self.0.copy_within(from..from + width * (most - 1), from - width);
            held = most - 1;
        }
        self.put(count, (held + 1) as i16);
        rows + held * width
    }

    /// What the training sessions add to cohesion, before the game halves
    /// what is above 30.
    pub fn training(&self) -> i32 {
        [self.sessions_13(), self.sessions_20(), self.sessions_33(), self.sessions_34()]
            .into_iter()
            .map(i32::from)
            .sum::<i32>()
            + 2 * i32::from(self.together())
    }
}

/// What shirts whose players sold, one record per human slot (0x1b0
/// bytes at `DAT_00a51ea8` + slot × 0x1b0; `FUN_00699351` copies them out
/// for the Trikots page, at the team's human slot [`Team::human`] − 1).
const TRIKOTS_AT: u32 = 0xa51ea8;

record! {
    /// A human club's shirt sales: fifty player ids and their counts.
    TrikotBlock, 0x1b0 - HEADER, base HEADER;
}

impl TrikotBlock {
    /// The sellers: fifty pairs of a player id and the shirts he sold
    /// (`FUN_00699351`'s entries at +0x20), those without a player left
    /// out, in the slot's own order.
    pub fn shirts(&self) -> Vec<(u16, i32)> {
        (0..50)
            .map(|k| (self.get::<u16>(0x20 + k * 8), self.get::<i32>(0x24 + k * 8)))
            .filter(|&(id, _)| id != 0)
            .collect()
    }

    /// The fifty rows of eight bytes whole, as `FUN_00699351` copies them
    /// out and `FUN_006993e0` back. The save writes this record over its
    /// raw block, so a change made through [`Records::block_mut`] is lost.
    pub fn rows(&self) -> &[u8] {
        &self.0
    }

    pub fn rows_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

/// The referees, by id (the save's blocks of their records, 0x20 before
/// their fields).
const REFEREE_AT: u32 = 0x19f4ed8;
const REFEREES: usize = 240;

/// The people who are not players: computer clubs' trainers and managers
/// and more (0x54 bytes at `DAT_00be3920` + id × 0x54, ids 1 to 1499).
const PERSON_AT: u32 = 0xbe3920;
const PERSONS: usize = 1500;

record! {
    /// A person: his names in the pool, and how safe his job is (0 safe,
    /// 1–2 wobbling, 3 and more about to go; `FUN_00732813`).
    Person, 0x54 - HEADER, base HEADER;
    0x20 => names, set_names: [u16; 2];
    /// His competence ("Komp.", `FUN_006317c6`'s byte +6).
    0x24 => competence, set_competence: i8;
    0x2d => job, set_job: u8;
    /// The kind of training a co-trainer plans, the row of his templates'
    /// odds (`FUN_006317c6`).
    0x26 => training_kind, set_training_kind: u8;
}

/// The stadiums of the teams played (0x290 bytes at `DAT_01a48138` + team
/// index × 0x290), and of the foreign ones (0xf0 at `DAT_01a3af38` + index
/// from the first foreign team): the name, the town, how many it holds
/// (`CArchivTabControl::FUN_006387fe` and `FUN_00638abb` show name and town).
const STADIUM_AT: u32 = 0x1a48138;
const FOREIGN_STADIUM_AT: u32 = 0x1a3af38;
const STADIUM_NAME: (usize, usize) = (0x22, 0x1e);
const STADIUM_TOWN: (usize, usize) = (0x40, 0x1c);
const STADIUM_CAPACITY: usize = 0x5c;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stadium {
    pub name: String,
    pub town: String,
    pub capacity: i32,
}

impl Stadium {
    fn new(bytes: &[u8]) -> Option<Self> {
        let at = |offset: usize| offset - HEADER;
        let capacity = bytes.get(at(STADIUM_CAPACITY)..at(STADIUM_CAPACITY) + 4)?;
        Some(Self {
            name: text(bytes.get(at(STADIUM_NAME.0)..)?, STADIUM_NAME.1),
            town: text(bytes.get(at(STADIUM_TOWN.0)..)?, STADIUM_TOWN.1),
            capacity: i32::from_le_bytes(capacity.try_into().ok()?),
        })
    }
}

/// Human managers, in their slots.
pub const MANAGERS: usize = 4;
const MANAGER_AT: u32 = 0xa62578;

record! {
    /// A human manager (0x2158 bytes at `DAT_00a62598` + slot × 0x2158;
    /// the save holds the record from there).
    Manager, 0x2158 - HEADER, base 0;
    /// His number among the humans, 1 to 4: his career record and his
    /// portfolio of shares stand at `0x8dc6e0[human − 1]`.
    0x1a => human, set_human: u16;
    /// The club: its country and its number there.
    0x1e => country, set_country: u16;
    0x20 => team, set_team: u16;
    /// 3: under contract.
    0x22 => status, set_status: u8;
    0x23 => level, set_level: u8;
    /// A player-manager's own career (dialog 403): how hard he trains,
    /// how hard he goes in a match, how rough he plays — 0 to 4, 0 to 4,
    /// 0 to 2 (the manager object's +0x28 to +0x2a).
    0x27 => own_play, set_own_play: [u8; 3];
    /// The rival he means to foul, a team-mate's id, 0 none (the object's
    /// +0x2c).
    0x2c => rival, set_rival: i16;
    0x2e => birth_day, set_birth_day: u8;
    0x2f => birth_month, set_birth_month: u8;
    0x30 => birth_year, set_birth_year: u16;
    /// His position as a player, the main one of the player standing for
    /// him (`FUN_006a3fc7` copies it to his player's +0x21d).
    0x32 => position, set_position: u8;
    /// His abilities at every level, seven a row: the fourth his authority
    /// (`Autorität`).
    0x34 => abilities, set_abilities: [[i16; 7]; 16];
    /// The age the doctor stops him at: once his age passes it, the
    /// doctor ends his game at the season's end (`FUN_006fceff`, which
    /// reads it as the manager object's +0x30; `FUN_006a3f6a` sets it to
    /// eighty when he is created).
    0x11c => age_limit, set_age_limit: u8;
    /// His nerves, 0 to 100 (the manager object's +0x32, `FUN_006be903`
    /// clamps them; the personal page's 5568).
    0x11e => nerves, set_nerves: i16;
    /// The nerves of all the weeks that marked him summed, and the
    /// count of those weeks (the manager object's +0x34 and +0x36,
    /// `FUN_00417a8a`; what reads them stands unported).
    0x120 => marks_sum, set_marks_sum: i16;
    0x122 => marks_weeks, set_marks_weeks: i16;
    /// His years as a trainer ("Trainerjahre", the manager object's +0x38).
    0x124 => trainer_years, set_trainer_years: i16;
    /// The black cash box (the manager object's +0xec …, `FUN_006a426b`
    /// copying ten words from +0x19c): what it holds; the share of the
    /// gates kept back for it and the share of a cup tie's gate kept from
    /// the opponent, as fractions; what of it is closed this season, by
    /// bit ([`crate::illegal`]); the club last incited against, by
    /// country and number.
    0x19c => black_cash, set_black_cash: i32;
    0x1a0 => gate_kept, set_gate_kept: f32;
    0x1a4 => cup_share_kept, set_cup_share_kept: f32;
    0x1a8 => illegal_closed, set_illegal_closed: u32;
    /// The opponent's player chosen to bribe (the object's +0x102).
    0x1b2 => bribe_target, set_bribe_target: u16;
    /// The human to attack, by his number, and his player chosen (the
    /// object's +0x100, +0x104).
    0x1b0 => attacked, set_attacked: u16;
    0x1b4 => attacked_player, set_attacked_player: u16;
    0x1b6 => incited, set_incited: [u16; 2];
    /// How the public, the fans and the media like him, 0 to 100.
    0x126 => popularity, set_popularity: [u8; 3];
    /// The mode his game is played in, as the globals' [`Globals::mode`]
    /// (the manager object's +0x40).
    0x12a => mode, set_mode: i16;
    /// When he signed with his club: day, month, year.
    0x17c => signed_day, set_signed_day: u8;
    0x17d => signed_month, set_signed_month: u8;
    0x17e => signed_year, set_signed_year: u16;
    /// Next to the board's confidence a small count (the manager
    /// object's +0x94, `FUN_006a426b`): the training day's player
    /// events act at code 8 once it stands at four and the manager's
    /// standing (`FUN_006a61e5`) below ten — the club's fit men then
    /// lose condition.  What lifts the count is not followed (meaning
    /// not traced further). The word behind it (+0x96) the interview's
    /// facts read under ten and at nought (meaning not traced).
    0x180 => unrest_count, set_unrest_count: i16;
    0x182 => second_count, set_second_count: i16;
    /// The national team he manages, by country number, 0 when he manages
    /// none: the manager object's +0x17e6, whose name the honours page
    /// writes with text 5566 (ERFOLGE.md, `FUN_006a426b`).
    0x1f72 => national_team, set_national_team: i16;
    /// The board's confidence in percent, and what it has on top
    /// (`FUN_007701b2` adds them up).
    0x184 => confidence, set_confidence: i16;
    0x186 => confidence_ups, set_confidence_ups: [u8; 2];
    0x188 => confidence_swings, set_confidence_swings: [i8; 2];
    /// The confidence at the end of each of the last ten periods, oldest
    /// first, 0 where there was none yet (the manager object's +0xa5).
    0x18a => confidence_history, set_confidence_history: [u8; 10];
    /// The board's confidences of the weeks that marked him summed,
    /// and the count of those weeks (the manager object's +0xb0 and
    /// +0xb2, `FUN_00417a8a`; what reads them stands unported).
    0x194 => confidence_sum, set_confidence_sum: i16;
    0x196 => confidence_weeks, set_confidence_weeks: i16;
    /// His options: the line-up's view in bits 0 to 3 (0 the pitch, else
    /// the list), the screen his turn starts on in bits 6 and 7, the
    /// short-term training as pictures in bit 8.
    0x212c => options, set_options: u32;
    /// How often his reports of other humans' players to the association
    /// were followed up (`f_2130`, raised to two at most by
    /// `FUN_006a662d`): from three on the doping screen refuses another
    /// (`FUN_006a660b`, `FUN_00517588`).
    0x2130 => doping_reports, set_doping_reports: i16;
    /// The transfer list's filters: the least strength shown, the
    /// leagues or country, all, new or the club's own players
    /// (TRANSFERLISTE.md).
    0x1f42 => least_strength, set_least_strength: i16;
    /// The years left of the manager's contract, which next season's squad
    /// shows him by (KADER-NAECHSTE-VERLIEHEN.md §2.5).
    0x172 => contract_years, set_contract_years: i16;
    /// The contract's pay: a fixed part and one on top for every point
    /// the season brings. The manager object's +0x50 and +0x54, where
    /// `FUN_006ddc1b` reads them for dialog 211's Vertrag (`FUN_006a426b`).
    0x15c => pay_fixed, set_pay_fixed: i32;
    0x160 => pay_point, set_pay_point: i32;
    /// The premiums the same contract carries: the cup rounds pay the
    /// trainer one for every round he reaches (`FUN_006cebcd`), a title, a
    /// promotion or a cup final pay the manager one (`FUN_006228c0`), and
    /// reaching the class goal pays him one (`FUN_0062292a`) — all into
    /// [`Manager::cash`] and into the club's bonuses paid. The manager
    /// object's +0x58, +0x5c and +0x60, the three behind the pay in
    /// `FUN_006a426b`'s copy of twenty bytes from +0x15c.
    0x164 => cup_premium, set_cup_premium: i32;
    0x168 => title_premium, set_title_premium: i32;
    0x16c => goal_premium, set_goal_premium: i32;
    /// The class his goal asks for: what the club's own season goal
    /// (team +0x136) stands at when the board sets it, copied into the
    /// manager object's +0x64; `FUN_0062292a` pays [`Manager::goal_premium`]
    /// once the place reaches it.
    0x170 => goal_class, set_goal_class: i16;
    /// What the game counts as his money, the first mark of the
    /// comparison with the other managers: the manager object's +0x98
    /// (`FUN_006dda52`; ERFOLGE.md §A.6).
    0x118 => cash, set_cash: i32;
    /// The five marks the season's calculation writes, and what the team
    /// was worth when he came: the comparison screen's parts 3 to 7, at
    /// the manager object's +0xc4 to +0xd8 (`FUN_006dda52`, `FUN_006a426b`).
    0x1f8 => team_start, set_team_start: i32;
    0x1fc => youth_marks, set_youth_marks: i32;
    0x200 => service_marks, set_service_marks: i32;
    0x204 => season_marks, set_season_marks: i32;
    0x208 => honour_marks, set_honour_marks: i32;
    /// What his level's history adds to the last mark of the comparison:
    /// the manager object's +0xd8 (`FUN_006dda52`).
    0x20c => standing_marks, set_standing_marks: i32;
    /// The two counts of titles the highscore lists add up (the manager
    /// object's +0xdc and +0xde, `FUN_00656e9b`).
    0x210 => titles, set_titles: [i16; 2];
    /// Two running figures the stations' rows carry when he leaves a club
    /// (the manager object's +0xe0 and +0xe2, `FUN_006fddfe`), never shown.
    0x214 => station_figures, set_station_figures: [i16; 2];
    /// What the hub shows him over a 3D picture at his next turn, by bit:
    /// bits 0 to 20 the records he broke, 0x4000000, 0x8000000 and
    /// 0x10000000 three more events; cleared at that turn (the manager
    /// object's +0xe4, [`crate::render`]).
    0x218 => render_events, set_render_events: u32;
    /// The game's difficulty, in the low seven bits: it pulls every mark
    /// of the comparison this way or that (`FUN_006a64c7`).
    0x114 => difficulty, set_difficulty: u16;
    /// The team-mate a player-manager makes friends with, by id
    /// (`FUN_006a6705`, `FUN_006a66dd`).
    0x1f66 => friend, set_friend: i16;
    0x1f6e => market_filter, set_market_filter: i16;
    0x1f70 => market_show, set_market_show: i16;
    /// How the week's player in individual training is chosen when nobody
    /// is: 0 not, else the least in form of all, of the eleven, of the
    /// keepers and defenders, the midfielders, the strikers.
    0x14a8 => individual_rule, set_individual_rule: u8;
    /// What the youth trainers are told to work on, the combo's seven
    /// choices in dialog 428 (its texts 3446 to 3452), 0 to 6; a new youth
    /// of a human club gets its kind's bit (`FUN_006354aa`, and the switch
    /// in [`crate::newplayer`]'s youth).
    0x14a9 => youth_focus, set_youth_focus: u8;
    /// A training camp's conditions: food, going out, control, 0 to 4.
    0x14aa => camp_rules, set_camp_rules: [u8; 3];
    /// 1: he plays in his own team too, a player-manager (the manager
    /// object's +0x26).
    0x2e8 => playing, set_playing: i16;
    /// What sets his standing apart from his level, in the bits of the
    /// byte its lowest stands in (`FUN_006a61e5`; ERFOLGE.md B.2).
    0x19c9 => level_bits, set_level_bits: u32;
    /// One more each week a human club marks him (the manager object's
    /// +0x17be, in the block the record keeps at +0x19ac,
    /// `FUN_00417a8a`); the level's tasks it feeds stand unported
    /// ([`crate::judging`]).
    0x19ae => task_weeks, set_task_weeks: i16;
}

/// The bits of a manager's options that choose the line-up's view.
const LINE_UP_VIEW: u32 = 0xf;
/// The bit that shows his short-term training as pictures (dialog 513).
const TRAINING_PICTURES: u32 = 0x100;

/// A manager's week templates: a name of 30 bytes and a week's sessions
/// each (the manager object's +0x38a). The block as it stands is what the
/// training strip writes to and reads from a `plan\*.Woc` file, so its
/// size is the file's size (see [`crate::training::week_file`]).
const TEMPLATES_AT: usize = 0x4d6;
pub const TEMPLATE_SIZE: usize = 0x33;
pub const TEMPLATE_NAME: usize = 30;
pub const TEMPLATES: usize = 18;
/// What he chose for each week of the game, counted from the first
/// season's start (the manager object's +0x720): the template, 1 more
/// than its number (0 none), and the player in individual training (0
/// none).
const WEEKS_AT: usize = 0x86c;
/// One entry's size, and so a fifty-strong `plan\*.pla` block divided by
/// fifty (see [`crate::training::plan_file`]).
pub const WEEK_SIZE: usize = 0x3a;
const WEEK_TEMPLATE: usize = 4;
const WEEK_PLAYER: usize = 6;
const WEEK_TEMPLATE_NAME: (usize, usize) = (8, 30);
const WEEK_PLAYER_NAME: (usize, usize) = (0x26, 20);
/// The season's weeks a manager plans.
pub const WEEKS: usize = 50;

/// A manager's formations: a name of ten bytes and the eleven's spots, x
/// and y in pitch pixels, each (the manager object's +0x118).
const FORMATIONS_AT: usize = 0x2f0;
const FORMATION_SIZE: usize = 0x36;
const FORMATION_NAME: usize = 10;

impl Manager {
    /// His formations, as the formations dialog offers them.
    pub fn formations(&self) -> Vec<(String, [(i16, i16); 11])> {
        (0..crate::lineup::FORMATIONS_OF_A_MANAGER)
            .map(|f| {
                let at = FORMATIONS_AT + f * FORMATION_SIZE;
                let name = text(&self.0[at..], FORMATION_NAME);
                let spots: [[i16; 2]; 11] = self.get(at + FORMATION_NAME);
                (name, spots.map(|[x, y]| (x, y)))
            })
            .collect()
    }

    /// Writes one of his formations whole, its name and spots, as a new
    /// manager gets the game's own (`FUN_00696d87`).
    pub fn set_formation(&mut self, formation: usize, name: &str, spots: [(i16, i16); 11]) {
        self.set_formation_name(formation, name);
        self.set_formation_spots(formation, spots);
    }

    /// Renames one of his formations, as the formations dialog's OK keeps
    /// the names its rename dialog gave (`FUN_0056e77a`).
    pub fn set_formation_name(&mut self, formation: usize, name: &str) {
        let at = FORMATIONS_AT + formation * FORMATION_SIZE;
        put_text(&mut self.0[at..at + FORMATION_NAME], name);
    }

    /// Writes one of his week templates, its name and sessions, as a new
    /// manager gets the game's own (`FUN_0074bfa8`).
    pub fn set_template(&mut self, template: usize, name: &str, week: [u8; 21]) {
        let at = TEMPLATES_AT + template * TEMPLATE_SIZE;
        put_text(&mut self.0[at..at + TEMPLATE_NAME], name);
        self.put(at + TEMPLATE_NAME, week);
    }

    /// Keeps where the eleven stand in one of his formations.
    pub fn set_formation_spots(&mut self, formation: usize, spots: [(i16, i16); 11]) {
        let at = FORMATIONS_AT + formation * FORMATION_SIZE + FORMATION_NAME;
        self.put(at, spots.map(|(x, y)| [x, y]));
    }

    /// His week templates: their names and sessions.
    pub fn templates(&self) -> Vec<(String, [u8; 21])> {
        (0..TEMPLATES)
            .map(|t| {
                let at = TEMPLATES_AT + t * TEMPLATE_SIZE;
                (text(&self.0[at..], TEMPLATE_NAME), self.get(at + TEMPLATE_NAME))
            })
            .collect()
    }

    /// Keeps his week templates whole: the 18 of a `plan\*.Woc` file, or
    /// the game's own ones the strip restores — it writes the block as it
    /// read it (`FUN_0059fb37`).
    pub fn set_templates(&mut self, block: &[u8]) {
        let size = TEMPLATES * TEMPLATE_SIZE;
        if block.len() == size {
            self.0[TEMPLATES_AT..TEMPLATES_AT + size].copy_from_slice(block);
        }
    }

    /// What he planned for a week of the season.
    pub fn week(&self, week: usize) -> crate::training::Week {
        let at = WEEKS_AT + week.min(WEEKS - 1) * WEEK_SIZE;
        let name = |(offset, len): (usize, usize)| text(&self.0[at + offset..], len);
        crate::training::Week {
            done: self.get::<u8>(at) != 0,
            kind: self.get(at + 1),
            condition: self.get(at + 2),
            freshness: self.get(at + 3),
            template: self.get(at + WEEK_TEMPLATE),
            player: self.get(at + WEEK_PLAYER),
            template_name: name(WEEK_TEMPLATE_NAME),
            player_name: name(WEEK_PLAYER_NAME),
        }
    }

    pub fn set_week(&mut self, week: usize, entry: &crate::training::Week) {
        let at = WEEKS_AT + week.min(WEEKS - 1) * WEEK_SIZE;
        self.put(at, u8::from(entry.done));
        self.put(at + 1, entry.kind);
        self.put(at + 2, entry.condition);
        self.put(at + 3, entry.freshness);
        self.put(at + WEEK_TEMPLATE, entry.template);
        self.put(at + WEEK_PLAYER, entry.player);
        for ((offset, len), name) in
            [(WEEK_TEMPLATE_NAME, &entry.template_name), (WEEK_PLAYER_NAME, &entry.player_name)]
        {
            let field = &mut self.0[at + offset..at + offset + len];
            let bytes: Vec<u8> =
                name.chars().map(|c| a3_files::bitmap_font::to_cp1252(c).unwrap_or(b'?')).collect();
            let n = bytes.len().min(len - 1);
            field[..n].copy_from_slice(&bytes[..n]);
            field[n..].fill(0);
        }
    }

    /// Whether his short-term training shows as pictures (`FUN_006a5cd5`).
    pub fn training_pictures(&self) -> bool {
        self.options() & TRAINING_PICTURES != 0
    }

    pub fn set_training_pictures(&mut self, pictures: bool) {
        let bit = if pictures { TRAINING_PICTURES } else { 0 };
        self.set_options(self.options() & !TRAINING_PICTURES | bit);
    }

    /// The screen his turn starts on: 0 with the menu bar, 1 the office,
    /// 2 the text menu, in bits 6 and 7 of his options (`FUN_006a5c3b`).
    pub fn menu_view(&self) -> u8 {
        (self.options() >> 6 & 3) as u8
    }

    /// Choosing that screen, as the dressing room's options do.
    pub fn set_menu_view(&mut self, view: u8) {
        let bits = u32::from(view & 3) << 6;
        self.set_options(self.options() & !(3 << 6) | bits);
    }

    /// Whether his line-up shows as a list (`FUN_006a5ba7`).
    pub fn list_view(&self) -> bool {
        self.options() & LINE_UP_VIEW != 0
    }

    /// Switches his line-up's view, as the turn does after the view's
    /// switch: the list is 1 (`FUN_006a5bcb`).
    pub fn set_list_view(&mut self, list: bool) {
        self.set_options(self.options() & !LINE_UP_VIEW | u32::from(list));
    }

    /// The board's confidence as the screens show it, from 0 to 100.
    pub fn shown_confidence(&self) -> i32 {
        let [a, b] = self.confidence_ups();
        let [c, d] = self.confidence_swings();
        let sum = i32::from(self.confidence())
            + i32::from(a)
            + i32::from(b)
            + i32::from(c)
            + i32::from(d);
        sum.clamp(0, 100)
    }

    /// Where the manager stands among his kind, from nothing to fifteen
    /// (`FUN_006a61e5`, ERFOLGE.md B.2): his level, with one for each of
    /// the bits 0x40 and 0x10, two for 0x80 and 0x20, three for 8 and 4
    /// and one off for 2 while he is below twelve, the 2 alone off at
    /// twelve and above.
    pub fn standing(&self) -> i32 {
        let bits = self.level_bits();
        let level = i32::from(self.level());
        let mut standing = level;
        if level < 12 {
            for (bit, by) in [(0x40, 1), (0x80, 2), (0x20, 2), (0x10, 1), (8, 3), (4, 3), (2, -1)] {
                if bits & bit != 0 {
                    standing += by;
                }
            }
            standing = standing.min(12);
        } else if bits & 2 != 0 {
            standing -= 1;
        }
        standing.clamp(0, 15)
    }
}

const MANAGER_FIRST_NAME: (usize, usize) = (0, 0xa);
const MANAGER_LAST_NAME: (usize, usize) = (0xa, 0x12);
const MANAGER_PORTRAIT: (usize, usize) = (0x1f20, 0x40);

impl Manager {
    pub fn first_name(&self) -> String {
        text(&self.0[MANAGER_FIRST_NAME.0..], MANAGER_FIRST_NAME.1)
    }

    pub fn last_name(&self) -> String {
        text(&self.0[MANAGER_LAST_NAME.0..], MANAGER_LAST_NAME.1)
    }

    /// Empties the record for a newcomer and writes his names in
    /// (`FUN_006a3b61`'s two `strcpy`).
    pub fn clear_with_names(&mut self, first: &str, last: &str) {
        self.0.fill(0);
        for ((at, len), name) in [(MANAGER_FIRST_NAME, first), (MANAGER_LAST_NAME, last)] {
            // Latin-1 stands in for Windows-1252 in the letters a name has.
            let bytes: Vec<u8> = name.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect();
            let n = bytes.len().min(len - 1);
            self.0[at..at + n].copy_from_slice(&bytes[..n]);
        }
    }

    /// The file of his portrait in the game's `portrait` folder (+0x1f20,
    /// `FUN_006a6423`).
    pub fn portrait(&self) -> String {
        text(&self.0[MANAGER_PORTRAIT.0..], MANAGER_PORTRAIT.1)
    }

    /// Writes the portrait file he chose: `strncpy` of at most 33 bytes
    /// and a NUL after them (`FUN_0067560d` with 0x21 from
    /// `CJobsucheAngebot::FUN_006a6475`).
    pub fn set_portrait(&mut self, name: &str) {
        let at = MANAGER_PORTRAIT.0;
        self.0[at..at + 0x22].fill(0);
        let bytes: Vec<u8> = name
            .chars()
            .take(0x21)
            .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
            .collect();
        self.0[at..at + bytes.len()].copy_from_slice(&bytes);
    }
}

/// The human managers' week planners (`CDatenTerminplaner`), by slot.
const PLANNER_AT: u32 = 0x1c39620;
/// A day of a planner: its kind, a flag, and what it is about.
pub const PLANNER_DAYS: usize = 378;
pub const PLANNER_ENTRY: usize = 0x1c;
const PLANNER_ENTRIES_AT: usize = 0x24;
/// The kind of appointment which names a club instead of a player: a
/// contract talk with one's own board or a negotiation with another
/// human's club.
pub const PLANNER_CLUB_KIND: u8 = 0x14;

record! {
    /// A manager's week planner: an appointment for every day of the season
    /// (`0x1c39620` + slot × 0x297c); his year calendar is one too.
    Planner, 10588, base HEADER;
}

/// An appointment of a planner: what kind of appointment (0 none), and the
/// player it is about, for the kinds about a player; for a negotiation with
/// another human's club or a contract talk with one's own board its country
/// (the player field's low byte) and its number.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Appointment {
    pub kind: u8,
    pub flag: u8,
    pub player: u16,
    pub club: i16,
}

impl Planner {
    pub fn day(&self, day: usize) -> Appointment {
        if day >= PLANNER_DAYS {
            return Appointment::default();
        }
        let at = PLANNER_ENTRIES_AT + day * PLANNER_ENTRY;
        Appointment {
            kind: self.get(at),
            flag: self.get(at + 1),
            player: self.get(at + 4),
            club: self.get(at + 6),
        }
    }

    /// A day's whole entry, as it is stored.
    pub fn entry(&self, day: usize) -> [u8; PLANNER_ENTRY] {
        if day >= PLANNER_DAYS {
            return [0; PLANNER_ENTRY];
        }
        self.get(PLANNER_ENTRIES_AT + day * PLANNER_ENTRY)
    }

    pub fn set_entry(&mut self, day: usize, entry: [u8; PLANNER_ENTRY]) {
        if day < PLANNER_DAYS {
            self.put(PLANNER_ENTRIES_AT + day * PLANNER_ENTRY, entry);
        }
    }

    /// The teams of a day's match in a year calendar, home first: their
    /// countries and numbers.
    pub fn teams(&self, day: usize) -> Option<[(u16, i16); 2]> {
        if day >= PLANNER_DAYS {
            return None;
        }
        let at = PLANNER_ENTRIES_AT + day * PLANNER_ENTRY;
        Some([(self.get(at + 8), self.get(at + 0xa)), (self.get(at + 0xc), self.get(at + 0xe))])
    }

    /// Books an appointment for a day (`FUN_0072e973`): the kind, flag 1
    /// and what it is about — a club kind's country in the player field's
    /// low byte and its number after. What else the day's entry held stays.
    pub fn book(&mut self, day: usize, appointment: Appointment) {
        if day < PLANNER_DAYS {
            let at = PLANNER_ENTRIES_AT + day * PLANNER_ENTRY;
            self.put(at, appointment.kind);
            self.put(at + 1, appointment.flag);
            if appointment.kind == PLANNER_CLUB_KIND {
                self.put(at + 4, appointment.player as u8);
                self.put(at + 6, appointment.club);
            } else {
                self.put(at + 4, appointment.player);
            }
        }
    }
}

/// The human managers' notepads, one page to a human (`CDatenNotizen`?).
const NOTE_AT: u32 = 0x8ed3e0;
/// A page: the text at `0x8ed3e0` + human × 0x420, which the game calls
/// `DAT_008ed400`.
pub const NOTE_LEN: usize = 0x400;
/// What the notepad writes back at most (`FUN_00528dfd`): a page less
/// the NUL it puts after the text.
pub const NOTE_MAX: usize = NOTE_LEN - 1;

record! {
    /// A human manager's notepad page, as the planner's notepad
    /// (`CDiNotizen`, dialog 397) shows and rewrites it.
    Note, NOTE_LEN, base HEADER;
}

impl Note {
    /// The text on the page, Windows-1252 up to its NUL.
    pub fn text(&self) -> String {
        text(&self.0, NOTE_MAX)
    }

    /// What OK writes (`FUN_00528dfd`): the text cut to a page less its
    /// NUL, the rest of the page cleared.
    pub fn set_text(&mut self, value: &str) {
        let bytes: Vec<u8> =
            value.chars().map(|c| a3_files::bitmap_font::to_cp1252(c).unwrap_or(b'?')).collect();
        let taken = bytes.len().min(NOTE_MAX);
        self.0[..taken].copy_from_slice(&bytes[..taken]);
        self.0[taken..].fill(0);
    }
}

/// The human clubs' individual training, by slot (`0xa50028` + slot ×
/// 0x7a0): forty players' choices ([`crate::individual::Entry`]).
const INDIVIDUAL_AT: u32 = 0xa50028;

record! {
    /// A human club's individual training.
    IndividualStore, crate::individual::ENTRIES * crate::individual::ENTRY, base HEADER;
}

impl IndividualStore {
    pub fn entries(&self) -> Vec<crate::individual::Entry> {
        self.0.chunks(crate::individual::ENTRY).map(crate::individual::Entry::read).collect()
    }

    pub fn set_entries(&mut self, entries: &[crate::individual::Entry]) {
        for (bytes, entry) in self.0.chunks_mut(crate::individual::ENTRY).zip(entries) {
            entry.write(bytes);
        }
    }
}

/// The human managers' year calendars, by slot (`0x1c2f030` + slot ×
/// 0x297c, the same entries as the planners'): the kind of every day of
/// the season — 6 a match, 7 a party, 8 an event.
const CALENDAR_AT: u32 = 0x1c2f030;

/// The block of globals around the date (`0xb5cb68`, its data from
/// `0xb5cb88`).
const GLOBALS_AT: u32 = 0xb5cb68;

record! {
    /// The globals of the game's date and its humans.
    Globals, 0x1590, base 0xb5cb88;
    /// Whether each human slot is in play: above 0.
    0xb5cb9c => slots, set_slots: [i16; MANAGERS];
    /// The humans by their numbers in the order they play, −1 after the
    /// last (`DAT_00b5cb92`).
    0xb5cb92 => order, set_order: [i16; MANAGERS];
    /// The game's mode: 0 to 8 a fixed number of seasons, 9 a career, 10
    /// the endless game (`DAT_00b5cbc6`).
    0xb5cbc6 => mode, set_mode: i16;
    /// Seasons so far, 1 in the first.
    0xb5cbc8 => seasons, set_seasons: u16;
    /// The funds' prices, which deposits are worth by (`DAT_00b5cc8c`).
    0xb5cc8c => fund_prices, set_fund_prices: [i32; 5];
    /// The bank's rates for loans and for the overdraft, in 1/100 %.
    0xb5cc80 => loan_rate, set_loan_rate: i16;
    /// What the money in the account earns, in 1/100 % (`DAT_00b5cc82`,
    /// which `FUN_006482a6` books on it).
    0xb5cc82 => balance_rate, set_balance_rate: i16;
    0xb5cc84 => overdraft_rate, set_overdraft_rate: i16;
    /// The credit rate less a band's cut, which only the new season's
    /// call-money rate weighs (`DAT_00b5cc88`, `FUN_00648a99`).
    0xb5cc88 => rate_below_credit, set_rate_below_credit: i16;
    /// What a repayable loan for a year costs, in 1/100 % (`DAT_00b5cc86`).
    0xb5cc86 => credit_rate, set_credit_rate: i16;
    /// What call money pays, in 1/100 % (`DAT_00b5cc8a`).
    0xb5cc8a => deposit_rate, set_deposit_rate: i16;
    /// How far the European cups are: the Champions League's stage (0 the
    /// qualifier, 1 and 2 the group stages, then the knock-out rounds) and
    /// the UEFA cup's round (EUROPAPOKAL-STAND.md).
    0xb5d164 => europe_stage, set_europe_stage: i16;
    0xb5d166 => uefa_round, set_uefa_round: i16;
    /// The start setting "Vorbereitung und Kalkulation" (dialog 256):
    /// normal 5, fast 7, only competitive matches 12.
    0xb5d152 => preparation, set_preparation: u8;
    /// The game options of the dressing room (dialog 503,
    /// `COptionenAnstoss3`): a byte each, "Vorbereitung" (`0xb5d152`)
    /// among them.
    0xb5d13c => game_options, set_game_options: [u8; 39];
    /// The match display as last chosen, kept by the options' OK unless it
    /// is 0x23 (`CUmkleide::FUN_005b1516`).
    0xb5d19c => last_display, set_last_display: u16;
    /// Which of a marked match's chances the live text tells
    /// (`DAT_00b5d178`, `FUN_0073ae43`): bit 1 the open attack, 2, 4, 8
    /// and 0x10 the duel's kinds 0xe, 0xf, 0x10 to 0x12 and 0xd; bit
    /// 0x400 opens open play's closing duel (kind 0x16).
    0xb5d178 => told_scenes, set_told_scenes: u16;
    /// What the 3D page of the match display's settings (dialog 159,
    /// `CKonfig3DSpiel`) keeps on OK (`DAT_00b5d176`, read only by the
    /// 3D match window): its eight checks' bits, the page's order of
    /// them taking 8, 0x10, 0x20, 0x40, 0x80, 1, 2 and 4 with them.
    0xb5d176 => settings_3d, set_settings_3d: u16;
    /// The countries played besides the main one: how many, which.
    0xb5cbae => more_count, set_more_count: i16;
    0xb5cbb0 => main_country, set_main_country: i16;
    0xb5cbb4 => more_countries, set_more_countries: [i16; 4];
    /// The year the game started in.
    0xb5cbca => start_year, set_start_year: u16;
    /// The transfer list's least strength, when no manager has one.
    0xb5d170 => least_strength, set_least_strength: i16;
    0xb5cbcc => year, set_year: u16;
    /// How many humans play.
    0xb5cbce => humans, set_humans: u16;
    /// Half weeks since the start.
    0xb5cbd2 => half_weeks, set_half_weeks: u16;
    /// Days since the start of the first season.
    0xb5cbd4 => day, set_day: u16;
    /// The day the week began with.
    0xb5cbd6 => week_start, set_week_start: i16;
    /// The game's day 0 is this many days after the first of July of the
    /// start year (`FUN_0067677e`).
    0xb5cbd8 => first_day, set_first_day: i16;
    0xb5cbda => date, set_date: [u16; 3];
    /// The day of the year, from 0.
    0xb5cbe0 => day_of_year, set_day_of_year: u16;
    /// Days in this year.
    0xb5cca4 => year_days, set_year_days: u16;
    /// The European ranking: 0x25 countries, a row of 0x24 bytes each
    /// starting with the country (`DAT_00b5d1a8`, `memset` 0x534).
    0xb5d1a8 => ranking, set_ranking: [u8; 37 * 0x24];
    /// The day each of the season's player lists last weighed a man
    /// ([`crate::player_rankings`], `DAT_00b5df6c`): the top scorers, the
    /// assisters, the scorers, the own goals, the free kicks, the
    /// penalties, the penalty killers, the fair play and the Treter.
    0xb5df6c => lists_moved, set_lists_moved: [i16; 9];
    /// A player for each position whose market value counts a fifth more,
    /// by id.
    0xb5dfd0 => stars, set_stars: [u16; 11];
    /// The best player of every ability, the field players' and the
    /// keepers' (the world's best, dialog 462).
    0xb5dfe6 => best_by_ability, set_best_by_ability: [i16; 16];
    0xb5e006 => best_keepers_by_ability, set_best_keepers_by_ability: [i16; 9];
    /// Where the game cycle goes on after loading (`FUN_006da3a9`): 998
    /// inside the week, the half weeks at a week's turn.
    0xb5d172 => resume, set_resume: u16;
    /// The season's weeks, one at its start (`FUN_0077655c`) and one more
    /// on every main country's club day (`FUN_007848fa`'s weekday 1).
    /// Nothing the decompile names reads it back.
    0xb5d1a4 => season_weeks, set_season_weeks: u16;
    /// A lottery drawn for every season after the first, below 1000 (the
    /// first season sets it to 1): only at 0 does Atlantis open for a
    /// training camp (`DAT_00b5d174`).
    0xb5d174 => lottery, set_lottery: u16;
}

impl Globals {
    /// Whether the game follows a country's matches: the main country's
    /// and the more ones' (`FUN_00676c03`).
    pub fn played(&self, country: i16) -> bool {
        let more = usize::try_from(self.more_count()).unwrap_or(0);
        self.main_country() == country
            || self.more_countries().iter().take(more).any(|&c| c == country)
    }

    /// The date of a day of the game (`FUN_0067677e`).
    pub fn date_of(&self, day: i16) -> Option<NaiveDate> {
        let start = NaiveDate::from_ymd_opt(self.start_year().into(), 7, 1)?;
        start.checked_add_signed(chrono::Duration::days(
            i64::from(day) + i64::from(self.first_day()),
        ))
    }
}

/// A table of luck the game draws anew each season: thirty numbers below 30,
/// a player's by his id (`DAT_00ae6de8`, `FUN_0065e659`).
const LUCK_AT: u32 = 0xae6de8;
record! {
    Luck, 60, base 0xae6de8;
    0xae6de8 => values, set_values: [i16; 30];
}

impl Luck {
    /// A player's luck.
    pub fn of(&self, id: u16) -> i16 {
        self.values()[usize::from(id) % 30]
    }
}

/// The block of tables by country (`0xae5b18`, its data from `0xae5b38`).
/// The transfers agreed for the season's end (`0x1be0b40`, `FUN_0070ffef`):
/// a u16 count and a u16 last page, then pages of 4004 bytes, each its own
/// count and two bytes before its 100 entries of 0x28 bytes
/// (`FUN_0070f77a`, `FUN_0070f410`); a save keeps 4000 of each.
const AGREED_AT: u32 = 0x1be0b40;
/// A club abroad's squad in its block (from the record's +0x20): the
/// count (+0x36), the ids (+0x38) up to its line-up (+0x92).
const ABROAD_SQUAD_COUNT: usize = 0x36 - 0x20;
const ABROAD_SQUAD: usize = 0x38 - 0x20;
const ABROAD_LINEUP: usize = 0x92 - 0x20;
const ABROAD_LINEUP_END: usize = ABROAD_LINEUP + 0xaa;
/// Where a team record keeps the same bytes (its eleven to its formation).
const TEAM_LINEUP: usize = 0x148;
const AGREED_PAGE: usize = a3_files::an3::LIST_PAGE;
const AGREED_PAGE_ENTRIES: usize = 100;
const AGREED_PAGE_HEAD: usize = 4;
const AGREED_ENTRY: usize = 0x28;

/// A transfer agreed: the player, the club selling him and the club
/// buying him (country and number), the fee, the contract's salary (in
/// 1000s), release fee (in 10.000s) and years, and the flag of a loan's
/// way home (KADER-NAECHSTE-VERLIEHEN.md §1.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Agreed {
    pub player: u16,
    pub seller: (u8, i16),
    pub buyer: (u8, i16),
    pub fee: u32,
    pub salary: u16,
    pub fixed_fee: u16,
    pub years: i8,
    pub flagged: bool,
}

/// The stock market (`0x8be408`, its data from +0x20): an i32 count, then
/// 0x108 bytes a listed club from +0x14.
const SHARES_AT: u32 = 0x8be408;
const SHARES_FIRST: usize = 0x14;
const SHARES_ENTRY: usize = 0x108;
const PRICES: usize = 52;

/// A club on the stock market: how many shares, and their price.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Listing {
    pub shares: i32,
    pub price: f32,
}

const COUNTRIES_AT: u32 = 0xae5b18;
record! {
    /// Tables by country.
    Countries, 0x129c, base 0xae5b38;
}

impl Countries {
    /// A country's slot among those with tables of their own: titles,
    /// archives, cups (`DAT_00ae5c97`).
    pub fn slot(&self, country: usize) -> u8 {
        self.get(0xae5c97 + country)
    }

    /// A country's leagues: the first's index among all leagues, how many
    /// (`DAT_00ae5fda`, `DAT_00ae60c4`).
    pub fn first_league(&self, country: usize) -> i16 {
        self.get(0xae5fda + 2 * country)
    }

    pub fn leagues(&self, country: usize) -> i16 {
        self.get(0xae60c4 + 2 * country)
    }

    /// Where the foreign teams start among all, for their stadiums
    /// (`DAT_00ae6304`).
    pub fn foreign_start(&self) -> i16 {
        self.get(0xae6304)
    }

    /// The European cups' names, the Champions League's and the UEFA
    /// cup's, as the new game set them (`DAT_00ae668e`, `DAT_00ae66ce`).
    pub fn cup_names(&self) -> [String; 2] {
        [0xae668e, 0xae66ce].map(|at| text(&self.0[at - Self::BASE..], 0x40))
    }

    /// The system a country's cup is played by (`DAT_00ae5d0c`).
    pub fn cup_system(&self, country: usize) -> u8 {
        self.get(0xae5d0c + country)
    }

    /// A key the game looks a country up by in the European ranking — by a
    /// slip, the country played in the slot of that number
    /// (`DAT_00ae5d8e`).
    pub fn ranking_key(&self, country: usize) -> i16 {
        self.get(0xae5d8e + 2 * country)
    }

    /// Where a country's clubs abroad start among those kept, from 1; 0
    /// none (`DAT_00ae5bad`).
    pub fn abroad(&self, country: usize) -> u8 {
        self.get(0xae5bad + country)
    }

    /// The country played in a slot: 1 the main one, then the more ones
    /// (`DAT_00ae5d8c`).
    pub fn slot_country(&self, slot: usize) -> i16 {
        self.get(0xae5d8c + 2 * slot)
    }

    /// How many teams a country has.
    pub fn team_count(&self, country: usize) -> i16 {
        self.get(0xae5e06 + 2 * country)
    }

    /// The index of a country's first team.
    pub fn first_team(&self, country: usize) -> i16 {
        self.get(0xae5ef0 + 2 * country)
    }

    /// How a country's clubs are kept: 1 and 2 its teams (1 with forty
    /// amateur clubs after them), others only abroad.
    pub fn kind(&self, country: usize) -> u8 {
        self.get(0xae61ae + country)
    }

    /// Whether a market entry of this country and number is a club whose
    /// team the game keeps (`FUN_00405024`'s first look): the countries of
    /// the first two kinds keep their teams; a country with clubs abroad
    /// only while the number stays below `DAT_00ae5c22`.
    pub fn keeps_club(&self, country: usize, number: i16) -> bool {
        matches!(self.kind(country), 1 | 2)
            || (self.abroad(country) != 0
                && number < i16::from(self.get::<u8>(0xae5c22 + country)))
    }

    /// Which of the country's crest files a club of it shows, from 0
    /// (`FUN_00696161`): its clubs keep their crests as their numbers change
    /// (`DAT_00ae6bb6` by the country's slot, `DAT_00ae670e` for a country
    /// of the second kind).
    pub fn crest(&self, country: usize, number: usize) -> Option<u8> {
        if number >= usize::try_from(self.team_count(country)).unwrap_or(0) {
            return None;
        }
        match self.kind(country) {
            1 => Some(self.get(0xae6bb6 + number + usize::from(self.slot(country)) * 0x6c)),
            2 if number < 8 => Some(self.get(0xae670e + country * 8 + number)),
            _ => None,
        }
    }

    /// Whether a country has team records (`DAT_00ae5b38`).
    pub fn has_teams(&self, country: usize) -> bool {
        self.get::<u8>(0xae5b38 + country) > 0
    }

    /// The name of a country's league by its place, the first to the
    /// amateurs, five of them (`0xae636e`, by the country's slot).
    pub fn league_name(&self, country: usize, place: usize) -> String {
        const AT: usize = 0xae636e;
        const SLOT: usize = 0xa0;
        const NAME: usize = 0x20;
        let at = AT + usize::from(self.slot(country)) * SLOT + place.min(4) * NAME - Self::BASE;
        self.0.get(at..).map_or_else(String::new, |b| text(b, NAME))
    }

    /// By which rule yellow cards add up to a suspension in a country's
    /// league and in its cup (`FUN_0074612e`, `FUN_007464a4`).
    pub fn card_rules(&self, country: usize) -> [i32; 2] {
        let system: u8 = self.get(0xae5c97 + country);
        self.get(0xae62cc + 8 * usize::from(system))
    }
}

/// One season record as the honours' personal pages keep it (dialog 174,
/// block `0x1ba9f38`, ten entries of 0x40 bytes; ERFOLGE.md §A.4): the
/// names, the season's points, the club he earned them at and the date.
pub struct SeasonMark {
    pub name: String,
    pub points: i32,
    /// Country and number; country 0 means none.
    pub club: (u8, i16),
    pub date: (u8, u8, u16),
}

/// One man's line in a club's book of the week's gained and lost
/// abilities: the entry's id and the bits of what he gained and lost
/// since the week began (the entries of `DAT_00ae3570`, read as three
/// shorts in the original's stride of `0xe`).
#[derive(Debug, PartialEq, Eq)]
pub struct WeekAbility {
    pub id: u16,
    pub gained: u16,
    pub lost: u16,
}

/// The book's room: the original loops its entries over `0..0x32`.
const WEEK_ABILITIES: usize = 0x32;

/// A savegame's records, and the save itself for everything not read into
/// them yet.
pub struct Records {
    /// By id.
    pub players: Vec<Player>,
    pub teams: Vec<Team>,
    /// By slot.
    pub managers: Vec<Manager>,
    pub globals: Globals,
    pub countries: Countries,
    /// The human clubs' extra data, by slot.
    pub extras: Vec<Extra>,
    /// The human clubs' shirt sales, by slot.
    pub trikots: Vec<TrikotBlock>,
    /// The human managers' week planners, by slot.
    pub planners: Vec<Planner>,
    pub calendars: Vec<Planner>,
    pub individual: Vec<IndividualStore>,
    /// The human managers' notepad pages, by slot.
    pub notes: Vec<Note>,
    /// The human clubs' books of abilities gained and lost since the
    /// week's start, by slot. Runtime only: the original keeps these at
    /// `DAT_00ae3550`, outside the save, and `to_save` writes nothing
    /// back.
    pub abilities_week: Vec<Vec<WeekAbility>>,
    /// The free men each played country's computer clubs take their
    /// managers from, by country slot ([`crate::staff_hires`]; fifty a
    /// slot at `DAT_008e0b58`, their counts at `DAT_008e0b40`). Runtime
    /// only: no save keeps them, and the original builds them anew where
    /// it reads them (`FUN_0040a31f`) — but for the new season's hiring,
    /// which takes them as the season's end left them.
    pub manager_lists: HashMap<u8, Vec<i16>>,
    /// The men struck from the transfer list since the day's start
    /// (`CDatenVonTransferliste` at `0x1c48c10`: a count at +0x20, up to
    /// a hundred entries of 0x10 bytes at +0x22,
    /// [`crate::transfer_week::Struck`]), shown by dialog 321. Runtime
    /// only: no save keeps them.
    pub struck: Vec<crate::transfer_week::Struck>,
    /// The league slots whose lists' last match figures the day's
    /// matches have yet to clear ([`crate::player_rankings::arm`],
    /// `DAT_01c446ec`). Runtime only, as in the original.
    pub(crate) lists_armed: [bool; crate::player_rankings::SLOTS],
    /// The two fan article agencies' offers the last human season start
    /// made ([`crate::agencies`], `DAT_01be0e18`, `DAT_01be0e20`).
    /// Runtime only: no save keeps them, so after a load they are nought.
    pub agency_offers: [crate::agencies::Offer; 2],
    /// The sponsors', boards', boards agencies' and outfitters' offers
    /// the last human season start made ([`crate::start_offers`]).
    /// Runtime only, like the agencies'.
    pub start_offers: crate::start_offers::StartOffers,
    /// The celebrity's tip the last pre-match walk drew
    /// ([`crate::sim::celebrity_tip`], `DAT_008ec6e8..`). Runtime only:
    /// no save keeps it, so after a load it is empty.
    pub celebrity_tip: crate::sim::CelebrityTip,
    pub luck: Luck,
    /// The pool of names the players' names point into.
    pub names: Vec<String>,
    /// By id.
    pub persons: Vec<Person>,
    /// The persons as the save held them. The replica keeps two copies of
    /// a person, this parsed one and the pool's block, and the screens and
    /// the staff rules write the block while the week's rules write the
    /// person; [`Records::to_save`] takes each byte from the copy that
    /// changed it.
    persons_read: Vec<Person>,
    /// By team index, and the foreign teams' from the first.
    pub stadiums: Vec<Stadium>,
    pub foreign_stadiums: Vec<Stadium>,
    /// The amateur clubs as the club cache loads them, as teams
    /// ([`crate::amateur_club`]), by their country's slot and their number
    /// past its teams: each built when [`Records::team`] first asks for
    /// it. Runtime only: the match day gives them back to their records.
    pub(crate) amateurs: Vec<std::cell::OnceCell<Option<Team>>>,
    save: Save,
}

/// The loader reads one object twice in each round of its first loop, the
/// league's crowds (`0xaf5d74[i]`), the second read over the first, and the
/// writer writes the object it holds twice. So the game holds a save's
/// second copy, and both copies it writes are alike: `Last` makes every
/// copy the last, as a load holds it; `First` makes every copy the first,
/// which [`Records::block_mut`] changes, as a write leaves them. Copies
/// left apart would hand the original's loader the list as it was read,
/// without the matches booked since.
enum Twins {
    Last,
    First,
}

fn align_twins(blocks: &mut [Block], keep: Twins) {
    let mut first: HashMap<String, usize> = HashMap::new();
    for k in 0..blocks.len() {
        let Some(&at) = first.get(&blocks[k].name) else {
            first.insert(blocks[k].name.clone(), k);
            continue;
        };
        match keep {
            Twins::Last => blocks[at].data = blocks[k].data.clone(),
            Twins::First => blocks[k].data = blocks[at].data.clone(),
        }
    }
}

impl Records {
    pub fn from_save(mut save: Save) -> io::Result<Self> {
        align_twins(&mut save.blocks, Twins::Last);
        let blocks: HashMap<&str, &[u8]> =
            save.blocks.iter().map(|block| (block.name.as_str(), block.data.as_slice())).collect();
        let block = |name: String| {
            blocks.get(name.as_str()).copied().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, format!("no block {name} in the save"))
            })
        };
        let mut players = Vec::with_capacity(PLAYERS);
        for id in 0..PLAYERS {
            let data = block(format!("players[{}]", id / PLAYERS_PER_BLOCK))?;
            players.push(Player::new(&data[(id % PLAYERS_PER_BLOCK) * Player::SIZE..])?);
        }
        let teams = (0..TEAMS)
            .map(|n| Team::new(block(format!("{TEAM_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let managers = (0..MANAGERS)
            .map(|n| Manager::new(block(format!("{MANAGER_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let extras = (0..MANAGERS)
            .map(|n| Extra::new(block(format!("{EXTRA_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let trikots = (0..MANAGERS)
            .map(|n| TrikotBlock::new(block(format!("{TRIKOTS_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let planners = (0..MANAGERS)
            .map(|n| Planner::new(block(format!("{PLANNER_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let calendars = (0..MANAGERS)
            .map(|n| Planner::new(block(format!("{CALENDAR_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let individual = (0..MANAGERS)
            .map(|n| IndividualStore::new(block(format!("{INDIVIDUAL_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let notes = (0..MANAGERS)
            .map(|n| Note::new(block(format!("{NOTE_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let globals = Globals::new(block(format!("{GLOBALS_AT:#x}"))?)?;
        let luck = Luck::new(block(format!("{LUCK_AT:#x}"))?)?;
        let countries = Countries::new(block(format!("{COUNTRIES_AT:#x}"))?)?;
        let names = block("names".to_owned())?.split(|&b| b == 0).map(cp1252).collect();
        let persons: Vec<Person> = (0..PERSONS)
            .map(|n| Person::new(block(format!("{PERSON_AT:#x}[{n}]"))?))
            .collect::<io::Result<_>>()?;
        let stadiums = |at: u32| -> Vec<Stadium> {
            (0..)
                .map_while(|n| blocks.get(format!("{at:#x}[{n}]").as_str()).copied())
                .map(|bytes| {
                    Stadium::new(bytes)
                        .unwrap_or(Stadium { name: String::new(), town: String::new(), capacity: 0 })
                })
                .collect()
        };
        let (stadiums, foreign_stadiums) = (stadiums(STADIUM_AT), stadiums(FOREIGN_STADIUM_AT));
        Ok(Self {
            players,
            teams,
            managers,
            globals,
            countries,
            extras,
            trikots,
            planners,
            calendars,
            individual,
            notes,
            abilities_week: (0..MANAGERS).map(|_| Vec::new()).collect(),
            agency_offers: Default::default(),
            start_offers: Default::default(),
            celebrity_tip: Default::default(),
            manager_lists: HashMap::new(),
            struck: Vec::new(),
            lists_armed: [false; crate::player_rankings::SLOTS],
            luck,
            names,
            persons_read: persons.clone(),
            persons,
            stadiums,
            foreign_stadiums,
            amateurs: (0..crate::amateur_club::VIEWS).map(|_| std::cell::OnceCell::new()).collect(),
            save,
        })
    }

    /// The records a new game starts from, before `FUN_00686684` and
    /// `FUN_0068716b` read the data files into them: every block of the
    /// save blank ([`Save::blank`]).
    pub fn blank() -> Self {
        Self::from_save(Save::blank()).expect("a blank save has every block the records read")
    }

    /// The save with the records written back into their blocks.
    pub fn to_save(&self) -> Save {
        let mut save = self.save.clone();
        align_twins(&mut save.blocks, Twins::First);
        let mut records: HashMap<String, Vec<(usize, &[u8])>> = HashMap::new();
        let mut put =
            |name: String, at: usize, bytes| records.entry(name).or_default().push((at, bytes));
        for (id, player) in self.players.iter().enumerate() {
            let at = (id % PLAYERS_PER_BLOCK) * Player::SIZE;
            put(format!("players[{}]", id / PLAYERS_PER_BLOCK), at, player.bytes());
        }
        for (n, team) in self.teams.iter().enumerate() {
            put(format!("{TEAM_AT:#x}[{n}]"), 0, team.bytes());
        }
        for (n, manager) in self.managers.iter().enumerate() {
            put(format!("{MANAGER_AT:#x}[{n}]"), 0, manager.bytes());
        }
        for (n, extra) in self.extras.iter().enumerate() {
            put(format!("{EXTRA_AT:#x}[{n}]"), 0, extra.bytes());
        }
        for (n, trikot) in self.trikots.iter().enumerate() {
            put(format!("{TRIKOTS_AT:#x}[{n}]"), 0, trikot.bytes());
        }
        for (n, planner) in self.planners.iter().enumerate() {
            put(format!("{PLANNER_AT:#x}[{n}]"), 0, planner.bytes());
        }
        for (n, calendar) in self.calendars.iter().enumerate() {
            put(format!("{CALENDAR_AT:#x}[{n}]"), 0, calendar.bytes());
        }
        for (n, store) in self.individual.iter().enumerate() {
            put(format!("{INDIVIDUAL_AT:#x}[{n}]"), 0, store.bytes());
        }
        for (n, note) in self.notes.iter().enumerate() {
            put(format!("{NOTE_AT:#x}[{n}]"), 0, note.bytes());
        }
        put(format!("{GLOBALS_AT:#x}"), 0, self.globals.bytes());
        put(format!("{LUCK_AT:#x}"), 0, self.luck.bytes());
        put(format!("{COUNTRIES_AT:#x}"), 0, self.countries.bytes());
        let changed: HashMap<String, usize> = (self.persons.iter().zip(&self.persons_read).enumerate())
            .filter(|(_, (person, read))| person != read)
            .map(|(n, _)| (format!("{PERSON_AT:#x}[{n}]"), n))
            .collect();
        for block in &mut save.blocks {
            for (at, bytes) in records.get(&block.name).into_iter().flatten() {
                block.data[*at..*at + bytes.len()].copy_from_slice(bytes);
            }
            if let Some(&n) = changed.get(&block.name) {
                let (person, read) = (self.persons[n].bytes(), self.persons_read[n].bytes());
                for (k, byte) in block.data.iter_mut().enumerate().take(person.len()) {
                    if person[k] != read[k] {
                        *byte = person[k];
                    }
                }
            }
        }
        // The writer stamps the save with the game's own date and with how
        // many men sit in the four manager slots (`FUN_00695bab`: day,
        // month and year from _DAT_00b5cbda, _DAT_00b5cbdc and
        // DAT_00b5cbde; the value counts the slots at _DAT_00b5cb9c).
        let [day, month, year] = self.globals.date();
        save.header.date = (day, month, year);
        save.header.value =
            u32::try_from(self.globals.slots().iter().filter(|s| **s > 0).count()).unwrap_or(u32::MAX);
        save
    }

    /// The generator's state, as the writer leaves it in the save: it
    /// writes `DAT_0089dcc0` and `DAT_0089dcc4` as blocks of their own
    /// (`FUN_006ed31e`), and the loader reads both back (`FUN_00678f07`)
    /// before only the first is reseeded (`CDiLoad.c:924`).
    pub fn set_random_state(&mut self, (s1, s2): (i64, i64)) {
        for (name, word) in [("0x89dcc0", s1), ("0x89dcc4", s2)] {
            if let Some(block) = self.block_mut(name) {
                block[..4].copy_from_slice(&(word as i32).to_le_bytes());
            }
        }
    }

    /// A block of the save the records do not read, by its name: an
    /// object's address, `[n]` for one of many.
    pub fn block(&self, name: &str) -> Option<&[u8]> {
        self.save.blocks.iter().find(|b| b.name == name).map(|b| b.data.as_slice())
    }

    /// The name of a country's amateur club, counted from its teams' end
    /// (`0x19f7fd0[slot]`, a name every 0x108 bytes from +0x23a), or of a
    /// club abroad (`0x1a28dd8[i]`, the name first; TRANSFERLISTE.md §3.3).
    pub fn amateur_club_name(&self, country: u8, k: usize) -> Option<String> {
        const AT: usize = 0x23a;
        const STEP: usize = 0x108;
        const LEN: usize = 0x40;
        let slot = self.countries.slot(usize::from(country));
        let block = self.block(&format!("0x19f7fd0[{slot}]"))?;
        Some(text(block.get(AT + k * STEP..)?, LEN))
    }

    /// The points a league win brings in a country (`FUN_006811cc`:
    /// `DAT_019f817e` in the country's slot of `0x19f7fd0`).
    pub fn win_points(&self, country: u8) -> i16 {
        const AT: usize = 0x18e;
        let slot = self.countries.slot(usize::from(country));
        self.block(&format!("0x19f7fd0[{slot}]"))
            .and_then(|b| b.get(AT..AT + 2))
            .map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    }

    /// The name of a country's cup, "DFB-Pokal" (`0x19f7fd0[slot]`, the
    /// first 0x20 bytes).
    pub fn national_cup_name(&self, country: u8) -> Option<String> {
        const LEN: usize = 0x20;
        let slot = self.countries.slot(usize::from(country));
        Some(text(self.block(&format!("0x19f7fd0[{slot}]"))?, LEN))
    }

    pub fn club_abroad_name(&self, country: u8, number: u16) -> Option<String> {
        const LEN: usize = 0x40;
        let first = usize::from(self.countries.abroad(usize::from(country)));
        let index = first.checked_sub(1)? + usize::from(number);
        Some(text(self.block(&format!("0x1a28dd8[{index}]"))?, LEN))
    }

    /// How many clubs abroad a country has (`DAT_00ae5c22`).
    pub fn abroad_count(&self, country: u8) -> u8 {
        self.countries.get(0xae5c22 + usize::from(country))
    }

    /// The block of a club abroad (`0x1a28dd8[k]`, from its +0x20), while
    /// its number stays below the country's count.
    fn abroad_block(&self, country: u8, number: u16) -> Option<String> {
        let first = usize::from(self.countries.abroad(usize::from(country)));
        (number < u16::from(self.abroad_count(country)))
            .then(|| first.checked_sub(1).map(|f| format!("0x1a28dd8[{}]", f + usize::from(number))))
            .flatten()
    }

    /// The squad of a club abroad: its count at +0x36, the ids from +0x38
    /// (`FUN_0063d5fa` loading them, `FUN_0063d860` writing them back).
    pub fn abroad_squad(&self, country: u8, number: u16) -> Option<Vec<u16>> {
        let b = self.block(&self.abroad_block(country, number)?)?;
        let count = usize::from(*b.get(ABROAD_SQUAD_COUNT)?);
        (0..count)
            .map(|k| b.get(ABROAD_SQUAD + 2 * k..ABROAD_SQUAD + 2 * k + 2).map(|w| u16::from_le_bytes([w[0], w[1]])))
            .collect()
    }

    pub fn set_abroad_squad(&mut self, country: u8, number: u16, ids: &[u16]) {
        let Some(name) = self.abroad_block(country, number) else { return };
        let Some(b) = self.block_mut(&name) else { return };
        let room = (ABROAD_LINEUP - ABROAD_SQUAD) / 2;
        let ids = &ids[..ids.len().min(room)];
        for (k, id) in ids.iter().enumerate() {
            b[ABROAD_SQUAD + 2 * k..ABROAD_SQUAD + 2 * k + 2].copy_from_slice(&id.to_le_bytes());
        }
        b[ABROAD_SQUAD_COUNT] = ids.len() as u8;
    }

    /// A club abroad's line-up bytes stored back from its club object as
    /// the walk gives it back (`FUN_0063d860`: club +0xa9a, 0xaa bytes,
    /// to the record's +0x92), taken from the team's +0x148 its load laid
    /// them at.
    pub fn set_abroad_lineup(&mut self, country: u8, number: u16, team: &Team) {
        let Some(name) = self.abroad_block(country, number) else { return };
        let Some(b) = self.block_mut(&name) else { return };
        for (k, at) in (ABROAD_LINEUP..ABROAD_LINEUP_END).enumerate() {
            if let Some(byte) = b.get_mut(at) {
                *byte = team.get::<u8>(TEAM_LINEUP + k);
            }
        }
    }

    /// A sponsor's name, by its number from 1 (`0xbdeea0`, a name every
    /// 0x16 bytes; the block holds the object past its 0x20 bytes of head).
    pub fn sponsor_name(&self, number: i16) -> Option<String> {
        const LEN: usize = 0x16;
        let k = usize::try_from(number).ok()?.checked_sub(1)?;
        Some(text(self.block("0xbdee80")?.get(k * LEN..)?, LEN))
    }

    /// An outfitter's name, by its number from 1 (`FUN_00732da7`; ten
    /// names every 0x16 bytes at `0xbdeda0`, the save block `0xbded80`).
    pub fn outfitter_name(&self, number: i16) -> Option<String> {
        const LEN: usize = 0x16;
        let k = usize::try_from(number).ok()?.checked_sub(1)?;
        Some(text(self.block("0xbded80")?.get(k * LEN..)?, LEN))
    }

    /// The season records the personal pages show (block `0x1ba9f38`;
    /// ERFOLGE.md §A.4). `FUN_006d6264` inserts them sorted at a season's
    /// end and a new game zeroes the block, so only entries with points
    /// are ones that were earned.
    /// The career record of the manager in slot `n` (ERFOLGE.md §A.1):
    /// what he won, where he worked, how often he was sacked.
    pub fn career(&self, n: usize) -> Option<&[u8]> {
        self.block(&format!("0xa4de58[{n}]"))
    }

    /// The same, to change.
    pub fn career_mut(&mut self, n: usize) -> Option<&mut [u8]> {
        self.block_mut(&format!("0xa4de58[{n}]"))
    }

    pub fn season_marks(&self) -> Vec<SeasonMark> {
        const ENTRY: usize = 0x40;
        let Some(block) = self.block("0x1ba9f38") else { return Vec::new() };
        (0..10)
            .filter_map(|i| block.get(i * ENTRY..i * ENTRY + ENTRY))
            .filter_map(|e| {
                let points = i32::from_le_bytes(e[0x34..0x38].try_into().ok()?);
                if points <= 0 {
                    return None;
                }
                let club = (e[0x38], i16::from_le_bytes(e[0x3a..0x3c].try_into().ok()?));
                let date = (e[0x3c], e[0x3d], u16::from_le_bytes(e[0x3e..0x40].try_into().ok()?));
                Some(SeasonMark { name: text(e, 0x34), points, club, date })
            })
            .collect()
    }

    /// Cut one more empty `size`-byte page onto the `CPtrList` at `at`,
    /// as `FUN_0043736a` allocates a node at the chain's end: the save
    /// counts the pages named `0x…[n]` and writes that count, so the new
    /// page goes after the last one it has — or after `follows`, the
    /// block the layout puts before the list, where it has none.
    pub fn add_page(&mut self, at: u32, follows: &str, size: usize) {
        let head = format!("{at:#x}[");
        let count = (0..).find(|n| !self.save.blocks.iter().any(|b| b.name == format!("{head}{n}]"))).unwrap();
        let last = self
            .save
            .blocks
            .iter()
            .rposition(|b| b.name.starts_with(&head))
            .or_else(|| self.save.blocks.iter().position(|b| b.name == follows))
            .unwrap_or(0);
        self.save.blocks.insert(
            last + 1,
            Block { name: format!("{head}{count}]"), offset: 0, size: 0, form: Form::Stored, data: vec![0; size] },
        );
    }

    /// The same, to change.
    pub fn block_mut(&mut self, name: &str) -> Option<&mut [u8]> {
        self.save.blocks.iter_mut().find(|b| b.name == name).map(|b| b.data.as_mut_slice())
    }

    /// A block to grow or cut: a list that takes its pages as it fills
    /// (`0x1be0b40`).
    pub fn block_vec_mut(&mut self, name: &str) -> Option<&mut Vec<u8>> {
        self.save.blocks.iter_mut().find(|b| b.name == name).map(|b| &mut b.data)
    }

    /// A person's name: both names, or the one he has (`FUN_00637cbb`).
    pub fn person_name(&self, id: u16) -> String {
        let Some(person) = self.persons.get(usize::from(id)).filter(|_| id != 0) else {
            return String::new();
        };
        match person.names() {
            [0, 0] => String::new(),
            [0, one] | [one, 0] => self.name(one).to_owned(),
            [first, last] => format!("{} {}", self.name(first), self.name(last)),
        }
    }

    /// A referee by id, 1 to 240: his name, competence and hardness
    /// (`FUN_0063161e`; 0x34 bytes at `DAT_019f4ef8` + id × 0x34).
    pub fn referee(&self, id: i16) -> Option<(&str, u8, u8)> {
        let id = usize::try_from(id).ok().filter(|id| (1..=REFEREES).contains(id))?;
        let bytes = self.block(&format!("{REFEREE_AT:#x}[{id}]"))?;
        let name = u16::from_le_bytes([*bytes.get(2)?, *bytes.get(3)?]);
        Some((self.name(name), *bytes.get(5)?, *bytes.get(6)?))
    }

    /// A referee's whole record, 0x34 bytes (`FUN_0063161e` copies its
    /// parts out of it); none outside 1 to 240.
    pub fn referee_record(&self, id: i16) -> Option<&[u8]> {
        let id = usize::try_from(id).ok().filter(|id| (1..=REFEREES).contains(id))?;
        self.block(&format!("{REFEREE_AT:#x}[{id}]"))
    }

    /// The same, to change (`FUN_006316f7` writes it back).
    pub fn referee_record_mut(&mut self, id: i16) -> Option<&mut [u8]> {
        let id = usize::try_from(id).ok().filter(|id| (1..=REFEREES).contains(id))?;
        self.block_mut(&format!("{REFEREE_AT:#x}[{id}]"))
    }

    /// A referee's country (his record's +4, `FUN_0063161e`), the foreign
    /// men's own.
    pub fn referee_country(&self, id: i16) -> Option<u8> {
        let id = usize::try_from(id).ok().filter(|id| (1..=REFEREES).contains(id))?;
        self.block(&format!("{REFEREE_AT:#x}[{id}]"))?.get(4).copied()
    }

    /// Whether a referee takes money (his record's +8, which the black
    /// cash box asks, `FUN_004c8823`).
    pub fn referee_corruptible(&self, id: i16) -> bool {
        let Some(id) = usize::try_from(id).ok().filter(|id| (1..=REFEREES).contains(id)) else {
            return false;
        };
        self.block(&format!("{REFEREE_AT:#x}[{id}]")).and_then(|b| b.get(8)).is_some_and(|&b| b != 0)
    }

    /// A referee's full name (`FUN_00637cbb`): first and last name, one
    /// alone where the other is none, nothing where both are.
    pub fn referee_name(&self, id: i16) -> Option<String> {
        let id = usize::try_from(id).ok().filter(|id| (1..=REFEREES).contains(id))?;
        let bytes = self.block(&format!("{REFEREE_AT:#x}[{id}]"))?;
        let part = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let (first, last) = (part(0), part(2));
        Some(match (first, last) {
            (0, 0) => String::new(),
            (0, l) => self.name(l).to_owned(),
            (f, 0) => self.name(f).to_owned(),
            (f, l) => format!("{} {}", self.name(f), self.name(l)),
        })
    }

    /// A name from the pool.
    pub fn name(&self, index: u16) -> &str {
        self.names.get(usize::from(index)).map_or("", String::as_str)
    }

    /// The team of a country's club, by its number there.
    pub fn team(&self, country: u16, number: u16) -> Option<&Team> {
        if let Some(at) = crate::amateur_club::view_at(self, country, number) {
            return self.amateurs[at].get_or_init(|| crate::amateur_club::view(self, country, number)).as_ref();
        }
        self.teams.get(self.team_index(country, number)?)
    }

    /// Where a country's club's team stands among the teams; none for a
    /// country whose clubs are kept abroad (`FUN_0063dd1c`: a country of
    /// neither kind 1 nor 2 with clubs abroad loads them by
    /// `FUN_0063d5fa`), whose first team the table leaves at nought.
    pub fn team_index(&self, country: u16, number: u16) -> Option<usize> {
        let c = usize::from(country);
        if !matches!(self.countries.kind(c), 1 | 2) && self.countries.abroad(c) != 0 {
            return None;
        }
        let first = usize::try_from(self.countries.first_team(country.into())).ok()?;
        Some(first + usize::from(number))
    }

    pub fn team_mut(&mut self, country: u16, number: u16) -> Option<&mut Team> {
        if let Some(at) = crate::amateur_club::view_at(self, country, number) {
            if self.amateurs[at].get().is_none() {
                let view = crate::amateur_club::view(self, country, number);
                let _ = self.amateurs[at].set(view);
            }
            return self.amateurs[at].get_mut().and_then(Option::as_mut);
        }
        let at = self.team_index(country, number)?;
        self.teams.get_mut(at)
    }

    pub fn player(&self, id: u16) -> Option<&Player> {
        (id != 0).then(|| self.players.get(usize::from(id))).flatten()
    }

    pub fn player_mut(&mut self, id: u16) -> Option<&mut Player> {
        (id != 0).then(|| self.players.get_mut(usize::from(id))).flatten()
    }

    /// The transfers agreed for the season's end.
    pub fn agreed(&self) -> Vec<Agreed> {
        let Some(block) = self.block(&format!("{AGREED_AT:#x}")) else { return Vec::new() };
        let word =
            |at: usize| block.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
        let count = usize::from(word(0) as u16);
        (0..count)
            .filter_map(|k| {
                let page = k / AGREED_PAGE_ENTRIES;
                let at = 4
                    + page * AGREED_PAGE
                    + AGREED_PAGE_HEAD
                    + k % AGREED_PAGE_ENTRIES * AGREED_ENTRY;
                let e = block.get(at..at + AGREED_ENTRY)?;
                let word = |o: usize| i16::from_le_bytes([e[o], e[o + 1]]);
                (word(0) != 0).then(|| Agreed {
                    player: word(2) as u16,
                    seller: (e[4], word(6)),
                    buyer: (e[8], word(0xa)),
                    fee: u32::from_le_bytes(e[0xc..0x10].try_into().unwrap()),
                    salary: word(0x10) as u16,
                    fixed_fee: word(0x16) as u16,
                    years: e[0x1c] as i8,
                    flagged: e[0x25] != 0,
                })
            })
            .collect()
    }

    /// A club's place on the stock market, by its country and number
    /// (`FUN_00405dbe`), and its price as it stands (`FUN_00407520`).
    pub fn listing(&self, country: u8, number: u8) -> Option<Listing> {
        let block = self.block(&format!("{SHARES_AT:#x}"))?;
        let count = usize::try_from(i32::from_le_bytes(block.get(0..4)?.try_into().ok()?)).ok()?;
        (0..count).find_map(|k| {
            let e = block.get(SHARES_FIRST + k * SHARES_ENTRY..)?.get(..SHARES_ENTRY)?;
            let word = |o: usize| i16::from_le_bytes([e[o], e[o + 1]]);
            if word(0x1c) != i16::from(country) || word(0x1e) != i16::from(number) {
                return None;
            }
            let ring = usize::try_from(word(0x24)).ok()? % PRICES;
            let at = 0x38 + ring * 4;
            Some(Listing {
                shares: i32::from_le_bytes(e[0x20..0x24].try_into().ok()?),
                price: f32::from_le_bytes(e[at..at + 4].try_into().ok()?),
            })
        })
    }

    /// The slot of the `n`th manager in play.
    pub fn human_slot(&self, n: usize) -> Option<usize> {
        self.globals.slots().iter().enumerate().filter(|(_, s)| **s > 0).nth(n).map(|(i, _)| i)
    }

    /// The name a player goes by: his nickname if he has one shown, else
    /// his first and last name (`FUN_006feb4d`).
    pub fn known_as(&self, id: u16) -> Option<String> {
        let r = self.player(id)?;
        Some(if r.shown() & 0x8000_0000 != 0 {
            self.name(r.nickname()).to_owned()
        } else {
            format!("{} {}", self.name(r.first_name()), self.name(r.last_name()))
        })
    }

    /// The name the live text calls a player by: his nickname if he has
    /// one shown, else his last name (`FUN_006fed6d`).
    pub fn called(&self, id: u16) -> Option<String> {
        let r = self.player(id)?;
        Some(self.name(if r.shown() & 0x8000_0000 != 0 { r.nickname() } else { r.last_name() }).to_owned())
    }

    /// The managers in play, in their slots.
    pub fn humans(&self) -> impl Iterator<Item = &Manager> {
        let slots = self.globals.slots();
        self.managers.iter().zip(slots).filter(|(_, slot)| *slot > 0).map(|(manager, _)| manager)
    }

    /// The club in a slot's book of abilities gained and lost since the
    /// week's start (`DAT_00ae3550 + (slot - 1) * 0x2dc`).
    pub fn abilities_week(&self, slot: u8) -> &[WeekAbility] {
        Self::week_slot(slot).and_then(|i| self.abilities_week.get(i)).map_or(&[], Vec::as_slice)
    }

    /// The index of a slot's book, if the slot holds a human club (the
    /// gates `FUN_00643633` and `FUN_00643673` demand the club's slot
    /// byte at +0x11de).
    fn week_slot(slot: u8) -> Option<usize> {
        usize::from(slot).checked_sub(1).filter(|&i| i < MANAGERS)
    }

    /// Book that a man gained or lost an ability this week: the bit of
    /// the ability drawn onto his entry, opening an entry if he has none
    /// (`FUN_006432bc` and `FUN_0064337d`, which end at the book's
    /// fifty entries).
    fn note_ability(&mut self, slot: u8, id: u16, gained: bool, ability: u16) {
        let Some(i) = Self::week_slot(slot) else { return };
        Self::book(&mut self.abilities_week[i], id, gained, ability);
    }

    fn book(book: &mut Vec<WeekAbility>, id: u16, gained: bool, ability: u16) {
        let bit = (1u32 << (ability & 0x1f)) as u16;
        match book.iter().position(|e| e.id == id) {
            Some(at) if gained => book[at].gained |= bit,
            Some(at) => book[at].lost |= bit,
            None if book.len() < WEEK_ABILITIES => book.push(WeekAbility {
                id,
                gained: if gained { bit } else { 0 },
                lost: if gained { 0 } else { bit },
            }),
            None => {}
        }
    }

    /// Book that a man gained an ability this week (`FUN_006432bc`'s
    /// writer behind the gate `FUN_00643633`).
    pub fn ability_gained(&mut self, slot: u8, id: u16, ability: u16) {
        self.note_ability(slot, id, true, ability);
    }

    /// Book that a man lost an ability this week (`FUN_0064337d`'s
    /// writer behind the gate `FUN_00643673`).
    pub fn ability_lost(&mut self, slot: u8, id: u16, ability: u16) {
        self.note_ability(slot, id, false, ability);
    }

    /// End a club's book of the week (`FUN_006436b3`'s clear).
    pub fn clear_abilities_week(&mut self, slot: u8) {
        if let Some(i) = Self::week_slot(slot) {
            self.abilities_week[i].clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_new_games_records_start_blank() {
        let records = Records::blank();
        assert_eq!((records.players.len(), records.teams.len(), records.managers.len()), (PLAYERS, TEAMS, MANAGERS));
        assert!(records.players.iter().all(|player| player.bytes().iter().all(|&b| b == 0)));
        assert!(records.teams.iter().all(|team| team.name().is_empty()));
        assert!(a3_files::an3::compare(&records.to_save(), &Save::blank()).blocks.is_empty());
    }

    /// The writer stamps the save it writes: the date from the game's own
    /// day and the number of filled manager slots (`FUN_00695bab`), and
    /// the generator's two words in blocks of their own
    /// (`FUN_006ed31e`) — which is what a loaded game reads back, only
    /// its first word reseeded after.
    #[test]
    fn the_write_stamps_the_save_with_date_and_generator() {
        let mut records = Records::blank();
        records.globals.set_date([9, 9, 2026]);
        records.globals.set_slots([3, 0, -1, -1]);
        records.set_random_state((123_456_789, 987_654_321));
        let save = records.to_save();
        assert_eq!(save.header.date, (9, 9, 2026));
        assert_eq!(save.header.value, 1);
        let word = |name: &str| {
            i32::from_le_bytes(save.block(name).unwrap().data[..4].try_into().unwrap())
        };
        assert_eq!([word("0x89dcc0"), word("0x89dcc4")], [123_456_789, 987_654_321]);
    }

    /// A person the week's rules changed — a club's trainer's streak after
    /// a result — reaches the save, and a byte of his pool block written
    /// directly, as the contacts screen writes a hired man's years, stays:
    /// the round trip's original kept both.
    #[test]
    fn the_save_takes_each_persons_byte_from_the_copy_that_changed_it() {
        let mut records = Records::blank();
        records.persons[7].put::<i16>(0x36, -2);
        records.block_mut(&format!("{PERSON_AT:#x}[7]")).unwrap()[0x2c - HEADER] = 3;
        let saved = Records::from_save(records.to_save()).unwrap();
        assert_eq!(saved.persons[7].get::<i16>(0x36), -2, "the rules' streak");
        assert_eq!(saved.persons[7].get::<u8>(0x2c), 3, "the screen's contract years");
        assert!(saved.persons[8].bytes().iter().all(|&b| b == 0), "nobody else");
    }

    #[test]
    fn fields_read_and_write_little_endian() {
        let mut bytes = vec![0; Team::SIZE];
        bytes[0x148 - HEADER..0x14c - HEADER].copy_from_slice(&[0xb9, 0x0c, 0xbc, 0x0c]);
        let mut team = Team::new(&bytes).unwrap();
        assert_eq!(team.lineup()[..2], [3257, 3260]);
        team.set_formation(3);
        assert_eq!(team.bytes()[0x1f0 - HEADER], 3);
        assert!(Team::new(&bytes[1..]).is_err());
    }

    #[test]
    fn the_options_name_the_screen_the_turn_starts_on() {
        let mut manager = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        for (bits, view) in [(0, 0), (1, 1), (2, 2)] {
            manager.set_options(0xb00 | bits << 6);
            assert_eq!(manager.menu_view(), view);
        }
    }

    #[test]
    fn a_note_page_holds_a_page_less_its_nul() {
        let mut note = Note::new(&vec![0; NOTE_LEN]).unwrap();
        note.set_text(&"x".repeat(NOTE_LEN + 7));
        assert_eq!(note.text().len(), NOTE_MAX);
        note.set_text("Toni übt");
        assert_eq!(note.text(), "Toni übt");
        assert_eq!(note.bytes()[10..], vec![0; NOTE_LEN - 10]);
    }

    /// The season's end keeps twenty seasons' balances, twenty transfer
    /// balances and fifty sponsor years: each new one stands behind the
    /// rest, and where the list is full it takes the oldest's place.
    #[test]
    fn the_archive_shifts_its_oldest_away() {
        let mut extra = Extra::new(&vec![0; Extra::SIZE]).unwrap();
        for year in 2000..2021i16 {
            let row = SeasonBalance {
                year,
                league: 1,
                place: 4,
                points: 30,
                goals: [40, 30],
                strength: 200,
                result: 1234,
            };
            extra.add_balance(row);
            extra.add_transfer(year, -1000);
        }
        for year in 2021..2072i16 {
            extra.add_sponsor(year, 500);
        }
        for year in 2000..2021i16 {
            extra.add_history(SeasonHistory {
                gates: i32::from(year),
                planned: 20_000,
                tickets: 9_000,
                level: 2,
            });
        }
        assert_eq!((extra.balance_count(), extra.transfer_count()), (20, 20));
        assert_eq!(extra.get::<i16>(0x20d0), 50);
        assert_eq!(extra.get::<i16>(0x23fc), 20);
        let history = extra.history();
        assert_eq!((history[0].gates, history[19].gates), (2001, 2020));
        assert_eq!(extra.get::<u8>(0x240c + 19 * 0x10), 1);
        let balances = extra.balances();
        assert_eq!((balances.first().unwrap().year, balances.last().unwrap().year), (2001, 2020));
        assert_eq!(balances[19].points, 30);
        assert_eq!(extra.transfers().last().copied().unwrap(), (2020, -1000));
        assert_eq!(extra.transfers().first().unwrap().0, 2001);
        let sponsors = extra.sponsors();
        assert_eq!((sponsors[0].0, sponsors.last().copied().unwrap()), (2022, (2071, 500)));
    }

    /// The book of the week draws one entry per man: gained and lost bits
    /// merge onto his entry, the same ability booked twice stays one bit,
    /// and past fifty men the book takes nothing (`FUN_006432bc` and
    /// `FUN_0064337d` loop their entries over `0..0x32`).
    #[test]
    fn the_weeks_book_draws_one_entry_per_man() {
        let mut book = Vec::new();
        Records::book(&mut book, 100, false, 4);
        Records::book(&mut book, 100, true, 1);
        Records::book(&mut book, 100, false, 4);
        Records::book(&mut book, 7, true, 15);
        assert_eq!(
            book,
            [
                WeekAbility { id: 100, gained: 1 << 1, lost: 1 << 4 },
                WeekAbility { id: 7, gained: 1 << 15, lost: 0 },
            ][..]
        );
        for id in 1..=WEEK_ABILITIES as u16 {
            Records::book(&mut book, id, false, 0);
        }
        assert_eq!(book.len(), WEEK_ABILITIES, "the whole book holds fifty men");
        assert!(!book.iter().any(|e| e.id == 50), "the fifty-first man goes unread");
        Records::book(&mut book, 999, true, 0);
        assert_eq!(book.len(), WEEK_ABILITIES, "past fifty the book is full");
        // A slot outside the humans' four books holds nothing and books
        // nothing (`FUN_00643633`'s gate reads the club's slot byte).
        assert_eq!(Records::week_slot(0), None);
        assert_eq!(Records::week_slot(1), Some(0));
        assert_eq!(Records::week_slot(MANAGERS as u8 + 1), None);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_saves_read_into_records_and_back() {
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut read = 0;
        for entry in std::fs::read_dir(dir.join("saves")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| !extension.eq_ignore_ascii_case("an3")) {
                continue;
            }
            let save = Save::read(&path).unwrap();
            let records = Records::from_save(save.clone()).unwrap();
            for (id, player) in records.players.iter().enumerate() {
                assert_eq!(usize::from(player.id()), id, "{}", path.display());
            }
            let humans: Vec<_> = records.humans().collect();
            assert_eq!(humans.len(), usize::from(records.globals.humans()), "{}", path.display());
            for manager in humans.iter().filter(|manager| manager.status() == 3) {
                let team = records.team(manager.country(), manager.team()).unwrap();
                assert!(!team.name().is_empty());
                let squad = team.players();
                assert!(!squad.is_empty());
                for id in team.lineup().into_iter().chain(team.bench()).filter(|&id| id != 0) {
                    assert!(
                        squad.contains(&id),
                        "{}: {id} plays, but is not in the squad",
                        path.display()
                    );
                }
                for id in squad {
                    assert!(!records.name(records.player(id).unwrap().last_name()).is_empty());
                }
            }
            assert!(a3_files::an3::compare(&save, &records.to_save()).blocks.is_empty());
            read += 1;
        }
        assert!(read > 0, "no saves in {}", dir.display());
    }
}
