//! The day's event texts: what a happening at a human club tells its
//! manager in a window of its own (`FUN_005f1eaf` and its helpers fill the
//! event block at `0xa2f6d8`, `FUN_005ef5cb` posts it as event 0xfc and
//! `FUN_005f2234` opens the window the text fits). The block of a plain
//! text event holds the code (+0x4, `DAT_00a2f6dc`), the club (+0xc and
//! +0xe, its bytes +0x104 and +0x103), the club's human manager (+0x10,
//! its byte +0x8a, `FUN_005ef826`) and the text (`DAT_00a2f700`). The
//! window is "Ereignis" up to 200 characters (dialog 51, `CEreignistext`),
//! the larger one beyond (dialog 435, `CEreignisTextMittel` up to 400,
//! `CEreignisTextGross` after) — and it is the first part alone that
//! sizes it, `FUN_005f2234` reading `strlen` of `DAT_00a2f700`. The post
//! waits until the window is closed, so the events come up in the middle
//! of the day, as they happen.
//!
//! The two-part events (`FUN_005f2114`, player events 24, 28, 39 and 40)
//! stand the second text in a second buffer (`DAT_00a2f8f4`) and put 2000
//! into the pause word `DAT_00a2f6ea`, which `FUN_005ef45d` clears again
//! with every reset. The window's thread (`FUN_00498139`) waits out the
//! pause and, unless OK closed the window before it (`+0xd18`), puts
//! "%s\n%s" of both buffers into the text (`OnUserC000_004981e9`).
//!
//! Posted here: the training day's events ([`crate::training_day`]) whose
//! texts the original builds of its texts alone or with the names of the
//! men concerned, the two-part ones with their second part in tow
//! ([`Fill::Headbutt`], [`Fill::Bomb`], [`Fill::NamedThen`]), those
//! standing a changed contentment value beside the text ([`Fill::Value`],
//! player events 10 to 14 and 16: `FUN_00601043` and `FUN_005f1f42` write
//! the block's kind 1 with its label and its values, and the window is
//! `CEreignis1Wert` whichever way the text runs), the day's news
//! ([`crate::news`]: its appointments and their loan news, its doping
//! news) and the youth week, which build their texts the same way, and
//! the market's news of an entry pushed to the floor of five euros
//! ([`crate::stock::roll_week`]: event 0x5e at texts 0x7cd and 0x7ce,
//! the row's name in its `%s` through [`Fill::Market`]), and the human
//! manager's own day ([`crate::private_news`]: a part of his stadium or
//! grounds finished under 0x5d, his wife and his board under 0x5e and
//! 0x5f, the black cash box's attacks under 0x5c and 0x61) and the rare
//! happening of one in a hundred ([`crate::human_day::rare_happening`]: a
//! referee in money trouble, the association's raised point bonus and its
//! lifted foreign limits, all under 0x5a without a club).
//! Not here: the training's ability and trait events (105 to 107), the session's own
//! injury and luck news (`FUN_0074a1ec`: text 0x396 with the next match
//! or 0x714, then 0x397 with the injury's name, and 0x332 to 0x33a), and
//! every happening the replica does not run — the money news
//! (`FUN_005e6153`, event 0x62) with the news of a paid youth salary
//! (`FUN_005e9cfb` at text 0x36b), the human manager's own news
//! (`FUN_005f0133`'s families of happenings, with the media part
//! `FUN_005f3baf` and the legal part `FUN_005e9ed1`), the ground and
//! spectator news (event
//! 0x57), the fine for fan violence (event 0x5e, text 0x709), the moved
//! club's contract news (`FUN_00716522`), the appointment kinds nothing
//! books (`FUN_006a7cfe`, `FUN_006a7f52`) and the start dialog's menu
//! news. The captain's complaint over the week's load
//! ([`crate::training_day::week_review`]) is posted here, and so is the
//! year calendar's club party ([`crate::party`], codes 0x54 and 0x53 in
//! the picture window).

use a3_files::saq::EventTexts;

use crate::records::Records;

/// The event window up to 200 characters (`IDD_EREIGNIS_TEXT`).
pub const EVENT_TEXT: u16 = 51;
/// The larger one (`IDD_EREIGNIS_TEXT_GROSS`).
pub const EVENT_TEXT_LARGE: u16 = 435;
/// The window of an event that changed a value, the block's kind 1
/// (`FUN_005ef4dd(1, …)`, `IDD_EREIGNIS_1WERT`); its text length never
/// matters (`FUN_005f2234`).
pub const EVENT_VALUE: u16 = 392;
/// The window of an event with a picture (`IDD_EREIGNIS_BILD`,
/// `CEreignisBild`), whatever its text's length: the codes 0x50, 0x53 to
/// 0x56 and 0x58 (`FUN_005f2234`).
pub const EVENT_PICTURE: u16 = 360;
/// The picture by the event's code (`CEreignisBild`'s `FUN_00496561`).
const PICTURES: [(u16, u16); 6] = [(0x56, 0x906), (0x55, 0x905), (0x54, 0x982), (0x53, 0x983), (0x58, 0x54a), (0x50, 0xcbe)];

/// The picture an event of `code` shows in its window, if it has one.
pub fn picture(code: u16) -> Option<u16> {
    PICTURES.iter().find(|&&(c, _)| c == code).map(|&(_, picture)| picture)
}

/// The longest text the small window takes (`strlen < 0xc9`).
const SMALL_MOST: usize = 0xc8;

/// The first season's first days without events while the option at
/// `DAT_00b5d19a` is set (`FUN_005ef56c`).
const QUIET_DAYS: u16 = 0x2a;
const QUIET_OPTION: usize = 0xb5d19a;

/// How a posted text takes the names of the men it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// The text as it stands (`FUN_005f1e86`).
    Plain,
    /// Its `%s` a man's name (`sprintf` with `FUN_006feb4d`, as
    /// `FUN_005ee5c0` does).
    Named(u16),
    /// Its `%s` a man's name and its `%d` a number (`sprintf` with
    /// `FUN_006feb4d`, as `FUN_005f04e0` tells a youth's new strength).
    NamedNumber(u16, i32),
    /// `%1` and `%2` two men's names (`FUN_005ee619` through
    /// `FUN_005eee7f`).
    Numbered(u16, u16),
    /// `%1` a man's name and `%2` his partner's first name, from the
    /// first names of his nation (`FUN_00600f2f` with `FUN_0070173f`).
    Partnered(u16),
    /// `%1` a man's name and `%2` nothing (`FUN_00600f2f` handed an
    /// empty string, as the news of a man's service is).
    NumberedOne(u16),
    /// `%1` … `%3` three men's names and `%4` nothing (`FUN_00601166`
    /// with two `FUN_006feb4d`, as a man's autobiography tells of two
    /// team-mates).
    NumberedThree(u16, u16, u16),
    /// `%1` and `%2` two men's names and `%3` one of the game's texts by
    /// its id, 0 none (`FUN_00601166` with `FUN_006feb4d` and
    /// `FUN_007335e0`, as the hobby two team-mates share is), `%4`
    /// nothing.
    NamesAndGame(u16, u16, u16),
    /// `%1` and `%2` two men's names and `%3` `%4` nothing
    /// (`FUN_00601166` with one `FUN_006feb4d`, its second name buffer
    /// left unfilled as it is when the wives bring two men together).
    Names(u16, u16),
    /// `%1` a man's name, `%2` his partner's first name and `%3` his
    /// ex's — her name of his partner's row (`FUN_00601166` with
    /// `FUN_0070173f` and `FUN_0070185c`), `%4` nothing.
    PartnerAndEx(u16),
    /// `%1` a man's name, `%2` his affair's first name and `%3` his
    /// wife's (`FUN_00601166` with `FUN_007017db` and `FUN_0070173f`).
    AffairAndWife(u16),
    /// `%1` a man's name, `%2` his wife's first name and his last name
    /// (`FUN_0070177c`, "%s %s"), `%3` her first name and `%4` nothing
    /// (`FUN_00601166` with `FUN_0070177c` and `FUN_0070173f`, or
    /// `FUN_00600f2f` with the first alone).
    WifeByName(u16),
    /// `%1` a man's name and `%2` his affair's first name
    /// (`FUN_00600f2f` with `FUN_007017db`).
    Affair(u16),
    /// `%1` a man's name, `%2` his partner's first name, `%3` his
    /// affair's and `%4` nothing (`FUN_00601166` with `FUN_0070173f` and
    /// `FUN_007017db`).
    PartnerAndAffair(u16),
    /// `%1` a man's name and `%2` the first name of his child of that
    /// number (`FUN_00600f2f` with `FUN_00701818`, the names at +0x288).
    Child(u16, u8),
    /// `%1` a man's name and `%2` … the first names of his `n` newborns,
    /// the children of number `k` upwards (`FUN_006012df` with
    /// `FUN_00701818`, the names at +0x288): three for triplets, two for
    /// twins with the third buffer left empty.
    Newborns(u16, u8, u8),
    /// A lead and the text behind it (`"%s %s"`): a man's name, or
    /// another text when there is none.
    Lead(Lead),
    /// The text one of the game's own (by its id in `ListeDerTexte.rh`,
    /// `FUN_00730300`) rather than `ereignis.saq`'s, its `%s` a man's
    /// name (as `FUN_0074d2b5` builds a trial's end).
    GameNamed(u16),
    /// The text's `v1` … `v20` the club's phrases (`FUN_00733486`), put
    /// in where the window shows it, with the world's club names.
    Club,
    /// The first `%s` a human manager's name, by his number
    /// (`FUN_006a537d`), the second an amount of money (`FUN_004daf8f`),
    /// written where the window shows it.
    FalseReport(u16, i32),
    /// Its first `%s` a man's name, the second one of the game's texts by
    /// its id, 0 none (`sprintf` with `FUN_006feb4d` and `FUN_007335e0`,
    /// as `FUN_005fd4ae` tells a man's new hobby).
    NamedGame(u16, u16),
    /// The two-part head-duel (`FUN_005f2114`, player event 24): the
    /// text's `%s` `%s` two men's surnames (`FUN_006fea7c`), the second
    /// part `part`'s text (0x23 to 0x26), its `%s` one man's surname
    /// when `named` is not 0. The last roll names the second man while
    /// the first goes out, as the original does.
    Headbutt(u16, u16, u16, u16),
    /// The two-part bomb of the training (`FUN_005f2114`, player event
    /// 28): `%s` the shooter's full name (`FUN_006feb4d`) with `"\n"`
    /// (`DAT_008900d2`) and the text 0x2b behind it; the second part
    /// 0x2c's `%s` the keeper's full name with `"\n"` and the text
    /// `tail` (0x2d or 0x2e) behind.
    Bomb(u16, u16, u16),
    /// Two-part (`FUN_005f2114`, player events 39 and 40): `%s` a man's
    /// full name (`FUN_006feb4d`), the second part the text `second`
    /// (0x3b or 0x3d) as it stands.
    NamedThen(u16, u16),
    /// `%1` a man's name, `%2` nothing (`FUN_00601043` through
    /// `FUN_005eee7f`, its second name buffer at `DAT_00a327d8` on never
    /// written) and the value pair `value` beside the text: the window
    /// `CEreignis1Wert` stands the number the part stood at and stands
    /// at now (player events 10 to 14 and 16).
    Value(u16, Value),
    /// `%1` a man's name and `%2` his partner's first name
    /// (`FUN_00601043` with `FUN_0070173f`), the value pair beside the
    /// text: a day with his girlfriend that cost him private content.
    PartnerValue(u16, Value),
    /// `%1` a man's name and `%2` his ex's first name (`FUN_00601043`
    /// with `FUN_0070185c`), the value pair beside the text.
    ExValue(u16, Value),
    /// `%1` and `%2` two men's names (`FUN_00601043` with
    /// `FUN_006feb4d`), the value pair of the first beside the text.
    NumberedValue(u16, u16, Value),
    /// `%1` a man's name, `%2` his ex's first name, `%3` the team-mate's
    /// name and `%4` nothing (`FUN_006012df` with `FUN_0070185c` and
    /// `FUN_006feb4d`), the value pair beside the text.
    ExAndMateValue(u16, u16, Value),
    /// Its `%s` the name of a market row, by its place in the market
    /// block (`FUN_00406917`'s news of an entry pushed to the floor of
    /// five euros, the name at `DAT_008be43c`).
    Market(usize),
    /// Its `%c` a stand's letter, 'A' for the stand 0 on, and its `%s`
    /// the reason, an event text by its id (`FUN_0060229f`'s delayed
    /// building).
    Delay(u8, u16),
    /// Its `%s` the club's president, first and last name from the name
    /// pool (`FUN_0069b558`'s "%s %s" over the team's +0x8f0 and +0x8f2).
    President,
    /// `%1` the leader of the club's opposition, first and last name
    /// from the name pool (`FUN_0069b6e7`'s "%s %s" over the team's
    /// +0x8f8 and +0x8fa, through `FUN_00610071`).
    Opposition,
    /// `%1` the club's president and `%2` its opposition's leader
    /// (`FUN_00610071` with `FUN_0069b558` and `FUN_0069b6e7`).
    PresidentAndOpposition,
    /// Its `%d` a number alone (`sprintf`, as `FUN_005f6eaf` tells the
    /// shirts thrown away).
    Number(i32),
    /// Its `%s` a staff person's name (`FUN_00637cbb`), as the
    /// co-trainer's news has it (`FUN_005f2090`, or `sprintf`).
    Staff(u16),
    /// Its `%s` a referee's name (`FUN_00637cbb` over the two names at
    /// his record's +0 and +2, which `FUN_0063161e` fetched), as the rare
    /// happening of a referee in money trouble has it.
    Referee(i16),
    /// Its `%s` `%s` two amounts of money (`FUN_004daf8f` twice into
    /// `FUN_005f32ce`: what was raised and what it stands at now), left
    /// for the window to write, as with [`Fill::FalseReport`].
    Money(i32, i32),
    /// Its `%s` a man's name, then `"\n"` (`DAT_008ab2dc`) and another
    /// event text by its id (`strcat`, as `FUN_0074b5d7` builds the
    /// captain's complaint over the load).
    NamedAndText(u16, u16),
    /// The media's three-part tale (`FUN_005f3baf` case 8): its text's
    /// `%s` a man's **surname** (`FUN_006fea7c`), then `", "`, the event
    /// text `second` (0xf7 or 0xf8 as a coin fell), `", "` and 0xf9 —
    /// three texts in `"%s, %s, %s"` (`0x88e414`) behind one another.
    SurnamedThen(u16, u16),
    /// The two-part event both of whose texts stand as they are
    /// (`FUN_005f2199`: `strcpy` of the two into `DAT_00a2f700` and
    /// `DAT_00a2f8f4`, the pause 2000 into `DAT_00a2f6ea`, as the law's
    /// riots tell theirs).
    Then(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    Player(u16),
    Text(u16),
}

/// What an event with a value changed (`FUN_005f1f42`): `art` says which
/// contentment part it is (`DAT_00a2f6ee`, the window's label shows the
/// game text 4771 "Trainer" `art` further — 4772 "Mannschaft" and 4774
/// "Ablenkung" among the player events), `before` and `after`
/// what it stood at and stands at (`DAT_00a2f6f4` and `DAT_00a2f6f6`):
/// the team part as the reasons leave it (`FUN_00700c42`) before, the
/// record's byte as the setter wrote it (`FUN_00700a6d`) after; the
/// distractions' both straight from the record (+0x294, `FUN_00701328`
/// and `FUN_00701210`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub art: u16,
    pub before: i16,
    pub after: i16,
}

/// An event as a rule posts it: the club, the event's code and the text's
/// id in `ereignis.saq` (the game's own for [`Fill::GameNamed`]) with what
/// goes into it. Its text is filled in
/// when it comes up ([`make`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Posted {
    pub club: (u16, u16),
    pub code: u16,
    pub text: u16,
    pub fill: Fill,
}

impl Posted {
    pub fn plain(club: (u16, u16), code: u16, text: u16) -> Self {
        Self { club, code, text, fill: Fill::Plain }
    }
}

/// The club's president by name (`FUN_0069b558`): his first and last
/// name's places in the name pool at the team's +0x8f0 and +0x8f2.
pub fn president(records: &Records, (country, number): (u16, u16)) -> String {
    records.team(country, number).map_or(String::new(), |t| {
        format!("{} {}", records.name(t.get::<u16>(PRESIDENT_NAMES)), records.name(t.get::<u16>(PRESIDENT_NAMES + 2)))
    })
}
const PRESIDENT_NAMES: usize = 0x8f0;

/// The leader of the club's opposition by name (`FUN_0069b6e7`): his
/// first and last name's places in the name pool at the team's +0x8f8
/// and +0x8fa.
pub fn opposition(records: &Records, (country, number): (u16, u16)) -> String {
    records.team(country, number).map_or(String::new(), |t| {
        format!("{} {}", records.name(t.get::<u16>(OPPOSITION_NAMES)), records.name(t.get::<u16>(OPPOSITION_NAMES + 2)))
    })
}
const OPPOSITION_NAMES: usize = 0x8f8;

/// An event ready for its window, its text filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub code: u16,
    /// The club, country and number.
    pub club: (u8, u16),
    /// The club's human manager, counted from 1; 0 for none.
    pub manager: u16,
    pub text: String,
    /// The second part of a two-part event (`DAT_00a2f8f4`), which the
    /// window joins behind the text after the pause; `None` for the
    /// one-part events.
    pub second: Option<String>,
    /// The value beside the text of the events that changed one, from
    /// [`Fill::Value`]; `None` for the plain text events.
    pub value: Option<Value>,
}

impl Event {
    /// The window the text fits (`FUN_005f2234`): a kind 1 block's text
    /// always stands in the value window, whatever its length, and a
    /// picture code's in the picture window; of the rest the first part
    /// alone sizes it, the second may run the window over.
    pub fn dialog(&self) -> u16 {
        if self.value.is_some() {
            EVENT_VALUE
        } else if picture(self.code).is_some() {
            EVENT_PICTURE
        } else if self.text.chars().count() <= SMALL_MOST {
            EVENT_TEXT
        } else {
            EVENT_TEXT_LARGE
        }
    }
}

/// Whether events stay away (`FUN_005ef56c`): the first season's first
/// 42 days with the option set.
pub fn quiet(records: &Records) -> bool {
    let g = &records.globals;
    g.day() < QUIET_DAYS && g.seasons() == 1 && g.get::<i16>(QUIET_OPTION) != 0
}

/// The event of a post, its text filled in; `game` gives the game's own
/// texts by id, `first_names` the nations' first names a hundred each
/// ([`crate::words::Words::first_names`]).
pub fn make(
    records: &Records,
    texts: &EventTexts,
    game: &dyn Fn(u16) -> String,
    first_names: &[String],
    posted: &Posted,
) -> Event {
    let saq = |id: u16| texts.get(usize::from(id)).unwrap_or_default();
    let name = |id: u16| records.known_as(id).unwrap_or_default();
    // His last name (`FUN_006fea7c`, the names at +0x1c0).
    let last = |id: u16| records.player(id).map(|p| records.name(p.last_name())).unwrap_or_default();
    // `FUN_0067503a(nation, number)` over the table `DAT_00b9f048`.
    let first_name = |id: u16, at: usize| {
        records
            .player(id)
            .and_then(|p| first_names.get(usize::from(p.names_nation()) * 100 + usize::from(p.get::<u8>(at))))
            .cloned()
            .unwrap_or_default()
    };
    // The partner's (+0x283), the affair's (+0x284), the ex's (+0x285).
    let partner = |id: u16| first_name(id, 0x283);
    let body = saq(posted.text);
    let text = match posted.fill {
        Fill::GameNamed(id) => game(posted.text).replacen("%s", &name(id), 1),
        Fill::Plain | Fill::Club | Fill::Money(..) | Fill::Then(..) => body.to_owned(),
        Fill::FalseReport(number, _) => {
            let who = usize::from(number)
                .checked_sub(1)
                .and_then(|m| records.managers.get(m))
                .map_or(String::new(), |m| format!("{} {}", m.first_name(), m.last_name()));
            body.replacen("%s", &who, 1)
        }
        Fill::Named(id) => body.replacen("%s", &name(id), 1),
        Fill::NamedGame(id, what) => {
            let what = if what == 0 { String::new() } else { game(what) };
            body.replacen("%s", &name(id), 1).replacen("%s", &what, 1)
        }
        Fill::NamedNumber(id, n) => body.replacen("%s", &name(id), 1).replacen("%d", &n.to_string(), 1),
        Fill::Numbered(one, other) => numbered(body, &[name(one), name(other)]),
        Fill::Partnered(id) => numbered(body, &[name(id), partner(id)]),
        Fill::NumberedOne(id) => numbered(body, &[name(id), String::new()]),
        Fill::NumberedThree(id, one, other) => numbered(body, &[name(id), name(one), name(other), String::new()]),
        Fill::NamesAndGame(one, other, what) => {
            let what = if what == 0 { String::new() } else { game(what) };
            numbered(body, &[name(one), name(other), what, String::new()])
        }
        Fill::Names(one, other) => numbered(body, &[name(one), name(other), String::new(), String::new()]),
        Fill::PartnerAndEx(id) => numbered(body, &[name(id), partner(id), first_name(id, 0x285), String::new()]),
        Fill::AffairAndWife(id) => numbered(body, &[name(id), first_name(id, 0x284), partner(id), String::new()]),
        Fill::WifeByName(id) => numbered(body, &[name(id), format!("{} {}", partner(id), last(id)), partner(id), String::new()]),
        Fill::Affair(id) => numbered(body, &[name(id), first_name(id, 0x284)]),
        Fill::PartnerAndAffair(id) => numbered(body, &[name(id), partner(id), first_name(id, 0x284), String::new()]),
        Fill::Child(id, k) => numbered(body, &[name(id), first_name(id, 0x288 + usize::from(k))]),
        Fill::Newborns(id, first, n) => {
            let mut args = vec![name(id)];
            args.extend((0..3).map(|k| {
                if k < usize::from(n) {
                    first_name(id, 0x288 + usize::from(first) + k)
                } else {
                    String::new()
                }
            }));
            numbered(body, &args)
        }
        Fill::Lead(lead) => {
            let lead = match lead {
                Lead::Player(id) => name(id),
                Lead::Text(id) => saq(id).to_owned(),
            };
            format!("{lead} {body}")
        }
        Fill::Headbutt(one, other, ..) => body.replacen("%s", &last(one), 1).replacen("%s", &last(other), 1),
        // The first half names the shooter, the keeper comes in the
        // second (`FUN_0060d1bf` case 0x18).
        Fill::Bomb(_, shooter, _) => format!("{}\n{}", body.replacen("%s", &name(shooter), 1), saq(0x2b)),
        Fill::NamedThen(id, _) => body.replacen("%s", &name(id), 1),
        // The third part stands at 0xf9 (`FUN_005f3baf` case 8's last
        // `FUN_005ef430`, which no `Posted` carries).
        Fill::SurnamedThen(id, part) => {
            format!("{}, {}, {}", body.replacen("%s", &last(id), 1), saq(part), saq(0xf9))
        }
        Fill::Value(player, _) => numbered(body, &[name(player), String::new()]),
        Fill::PartnerValue(id, _) => numbered(body, &[name(id), partner(id)]),
        Fill::ExValue(id, _) => numbered(body, &[name(id), first_name(id, 0x285)]),
        Fill::NumberedValue(one, other, _) => numbered(body, &[name(one), name(other)]),
        Fill::ExAndMateValue(id, mate, _) => {
            numbered(body, &[name(id), first_name(id, 0x285), name(mate), String::new()])
        }
        Fill::Market(row) => {
            // The row's name as the market block carries it, from the
            // entry's start up to the next nought (`DAT_008be43c`).
            let at = 0x14 + row * 0x108;
            let name = records.block("0x8be408").map_or(String::new(), |b| {
                let field = b.get(at..(at + 0x108).min(b.len())).unwrap_or_default();
                a3_files::sav::cp1252(field.split(|&c| c == 0).next().unwrap_or_default())
            });
            body.replacen("%s", &name, 1)
        }
        Fill::Delay(stand, reason) => {
            body.replacen("%c", &char::from(b'A'.wrapping_add(stand)).to_string(), 1).replacen("%s", saq(reason), 1)
        }
        Fill::President => body.replacen("%s", &president(records, posted.club), 1),
        Fill::Opposition => numbered(body, &[opposition(records, posted.club)]),
        Fill::PresidentAndOpposition => {
            numbered(body, &[president(records, posted.club), opposition(records, posted.club)])
        }
        Fill::Number(n) => body.replacen("%d", &n.to_string(), 1),
        Fill::Staff(id) => body.replacen("%s", &records.person_name(id), 1),
        Fill::Referee(id) => body.replacen("%s", &records.referee_name(id).unwrap_or_default(), 1),
        Fill::NamedAndText(id, tail) => format!("{}\n{}", body.replacen("%s", &name(id), 1), saq(tail)),
    };
    // The second part of the two-part events (`DAT_00a2f8f4`).
    let second = match posted.fill {
        Fill::Headbutt(_, _, part, named) => {
            let words = saq(part);
            Some(if named == 0 { words.to_owned() } else { words.replacen("%s", &last(named), 1) })
        }
        Fill::Bomb(keeper, _, tail) => {
            Some(format!("{}\n{}", saq(0x2c).replacen("%s", &name(keeper), 1), saq(tail)))
        }
        Fill::NamedThen(_, part) => Some(saq(part).to_owned()),
        Fill::Then(part) => Some(saq(part).to_owned()),
        _ => None,
    };
    let value = match posted.fill {
        Fill::Value(_, value)
        | Fill::PartnerValue(_, value)
        | Fill::ExValue(_, value)
        | Fill::NumberedValue(_, _, value)
        | Fill::ExAndMateValue(_, _, value) => Some(value),
        _ => None,
    };
    let (country, number) = posted.club;
    let manager = records.team(country, number).map_or(0, |t| u16::from(t.human()));
    Event { code: posted.code, club: (country as u8, number), manager, text, second, value }
}

/// `%1` … `%99` replaced by `args` (`FUN_005eee7f`): one or two digits,
/// the first not 0; a number past the arguments leaves a '?', an empty
/// argument takes the blank behind it along.
pub fn numbered(text: &str, args: &[String]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let digit = |c: Option<&char>| c.and_then(|c| c.to_digit(10));
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let first = digit(chars.get(i + 1)).filter(|&d| d > 0);
        let (Some(first), '%') = (first, chars[i]) else {
            out.push(chars[i]);
            i += 1;
            continue;
        };
        let mut k = first as usize - 1;
        i += 2;
        if let Some(second) = digit(chars.get(i)) {
            k = (k + 1) * 10 + second as usize - 1;
            i += 1;
        }
        match args.get(k) {
            Some(arg) => {
                if arg.is_empty() && chars.get(i) == Some(&' ') {
                    i += 1;
                }
                out += arg;
            }
            None => out.push('?'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_names_go_in_by_their_number() {
        let names = ["Moore".to_owned(), "Klaus".to_owned()];
        assert_eq!(numbered("%1 trifft %2, %1 lacht.", &names), "Moore trifft Klaus, Moore lacht.");
        assert_eq!(numbered("%3 und %12", &names), "? und ?");
        assert_eq!(numbered("100% %0", &names), "100% %0");
        assert_eq!(numbered("%1 kommt", &[String::new()]), "kommt");
    }

    #[test]
    fn a_text_past_two_hundred_takes_the_large_window() {
        let event = |n: usize| Event {
            code: 99,
            club: (1, 1),
            manager: 1,
            text: "x".repeat(n),
            second: None,
            value: None,
        };
        assert_eq!(event(200).dialog(), EVENT_TEXT);
        assert_eq!(event(201).dialog(), EVENT_TEXT_LARGE);
    }

    #[test]
    fn an_event_with_a_value_always_takes_392() {
        let event = |n: usize| Event {
            code: 99,
            club: (1, 1),
            manager: 1,
            text: "x".repeat(n),
            second: None,
            value: Some(Value { art: 1, before: 100, after: 96 }),
        };
        assert_eq!(event(10).dialog(), EVENT_VALUE);
        assert_eq!(event(300).dialog(), EVENT_VALUE);
    }
}
