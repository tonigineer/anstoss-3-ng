//! A human club's own merchandise (dialog 56, `CFanartikelKaufen`): the
//! range of up to forty articles with their stock and orders, the fans'
//! discount, the buyer and the marketing man, and the buying itself.
//!
//! The range lives at `0xa32880 + (slot − 1) · 0xd54` (save block
//! `0xa32860[slot − 1]`, which holds that memory from +0); the dialog
//! copies it (`FUN_00614089`), works on the copy and writes it back on OK
//! (`FUN_0061412d`). The kinds of article are the program's table at
//! `0x890180`, 0x45 records of 0x1c bytes.

use std::io;

use a3_files::exe::Exe;

use crate::records::{Records, Team};

/// The save block of a human slot's range, by its slot from 0.
pub fn block_name(slot: usize) -> String {
    format!("{RANGE_AT:#x}[{slot}]")
}

const RANGE_AT: u32 = 0xa32860;
pub const ARTICLES: usize = 40;
const ARTICLE: usize = 0x50;
/// An article: in the range, the kind, the markup on the kind's price in
/// percent, the pieces in stock, those ordered by the weeks they still
/// take (1 to 4), the pieces sold and the money taken last week.
const ACTIVE: usize = 0;
const KIND: usize = 2;
const MARKUP: usize = 6;
/// How much the fans like the article, 0 to 0x50 (+8).
const POPULARITY: usize = 8;
const STOCK: usize = 0xc;
const ORDERED: usize = 0x10;
const SOLD: usize = 0x20;
/// Left out of buying them all; the nine weeks' sales before the last.
const EXCLUDED: usize = 1;
const PAST_SALES: usize = 0x28;
const PAST_WEEKS: usize = 9;
/// Where the nine week's sales stand after they shifted on
/// (`FUN_00611336`), and what the article sold last week (+0x48).
const HISTORY: usize = 0x24;
const PAST_WEEK_SOLD: usize = 0x48;
/// Where a range marks the kinds it has given up, a byte each.
const GIVEN_UP: usize = 0xce2;
const TAKEN: usize = 0x4c;
/// The buyer and the marketing man, hired; the fans' discount in percent,
/// below nought a surcharge; the goalkeeper's and the other name some
/// articles carry (`%1`, `%5`), each with its flag.
const BUYER: usize = 0xc84;
const MARKETING: usize = 0xc88;
const FANS_DISCOUNT: usize = 0xc8c;
const STOCK_VALUE_AT_START: usize = 0xc90;
const KEEPER_SET: usize = 0xc98;
const OTHER_SET: usize = 0xc9a;
const KEEPER_NAME: (usize, usize) = (0xc9c, 0x1e);
const OTHER_NAME: (usize, usize) = (0xcba, 0x1e);
/// No article holds more pieces, in stock and ordered (`FUN_0061157e`).
const MOST_PIECES: i32 = 999_999;

/// The kinds' records: the name's text, the picture, what a piece is
/// bought and sold at in cents.
const KINDS_AT: u32 = 0x890180;
pub const KINDS: usize = 0x45;
const KIND_SIZE: usize = 0x1c;

/// The order sizes on the dialog's spinner (`0x880bc4`), the one it
/// starts at, and the rebate each size earns (`FUN_006109d5`).
pub const ORDER_SIZES: [i32; 11] = [50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000, 100000];
pub const FIRST_ORDER_SIZE: usize = 3;

/// The yearly wages of the buyer and the marketing man
/// (`DAT_00a3b378` = 120 · 1000, `DAT_00a3b368` = 240 · 1000), of which a
/// newly hired one costs the season's months still to come.
pub const BUYER_WAGE: i32 = 120_000;
pub const MARKETING_WAGE: i32 = 240_000;

/// A kind of article; one of the first four, which every range keeps,
/// is fixed (+0x10 is 1) — and that fixed word's neighbour at +0x12 is a
/// base popularity, read by a new article at the *place* whose table
/// record is fixed, not by the kind's own (`FUN_00610ed0`). The high bit
/// of the word at +0x14 (`DAT_00890194`) marks the kinds whose weeks
/// never change: seven of them in the original's table, and they stand at
/// one week.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kind {
    pub name: u16,
    pub picture: u16,
    pub bought_at: i32,
    pub sold_at: i32,
    pub fixed: u16,
    /// The word at +0x12, the popularity of a new article at a fixed
    /// record's place.
    pub pop: u16,
    pub weeks_fixed: bool,
    /// The whole word at +0x14 (`DAT_00890194`), which also says when
    /// and for whom the kind sells ([`Range::sell_others`]).
    pub flags: u32,
}

pub struct MerchandiseTables {
    pub kinds: Vec<Kind>,
    /// What an article of a standing kind moves the club's people by,
    /// by its age up to four (`DAT_0089090c`, four words).
    pub standing: [i16; 4],
}

/// The words of [`MerchandiseTables::standing`].
const STANDING_AT: u32 = 0x89090c;
/// An article's age in sales days of an even day (+4), at most 0x68.
const AGE: usize = 4;
const AGE_MOST: i16 = 0x68;
/// The kinds' flags (`DAT_00890194`): the goal's sign doubles or halves
/// it; only in November and December; only in March and April; five
/// that want the range's bits at +0xc94; a man of the club the keeper's
/// or the other name stands for; the popularity's drift by the season;
/// and the three standings an article moves on an even day.
const BY_GOAL: u32 = 0x20;
const WINTER: u32 = 0x80;
const SPRING: u32 = 0x100;
const NEEDS_BITS: [(u32, u16); 5] = [(0x200, 1), (0x400, 2), (0x800, 4), (0x1000, 8), (0x2000, 0x10)];
/// The flags that set a new article's popularity when it enters the
/// range (`FUN_00610ed0`): fifteen for one kind, one for another over
/// the base, then 50, 40, 50, 30 and 50 in turn for the kinds wanting a
/// bit of the range's +0xc94, and eight a piece over twenty for the
/// four selections the named-man kinds read of the club's country.
const POP_FIFTEEN: u32 = 0x10;
const POP_ONE: u32 = 0x40;
const POP_BY_BITS: [(u32, i16); 5] = [(0x200, 0x32), (0x400, 0x28), (0x800, 0x32), (0x1000, 0x1e), (0x2000, 0x32)];
const POP_BY_SELECTIONS: u32 = 0x4000;
const BITS: usize = 0xc94;
const KEEPER_MAN: u32 = 0x4000_0000;
const OTHER_MAN: u32 = 0x1000_0000;
const SEASONAL: u32 = 0x100_0000;
const MOVES: [u32; 3] = [1, 2, 4];

impl MerchandiseTables {
    pub fn load(exe: &Exe) -> io::Result<Self> {
        let words = exe.u32s(KINDS_AT, KINDS * KIND_SIZE / 4)?;
        let kinds = words
            .chunks(KIND_SIZE / 4)
            .map(|k| Kind {
                name: k[0] as u16,
                picture: k[1] as u16,
                bought_at: k[2] as i32,
                sold_at: k[3] as i32,
                fixed: k[4] as u16,
                pop: (k[4] >> 16) as u16,
                weeks_fixed: k[5] & 0x8000_0000 != 0,
                flags: k[5],
            })
            .collect();
        let w = exe.u32s(STANDING_AT, 2)?;
        let standing = [w[0] as i16, (w[0] >> 16) as i16, w[1] as i16, (w[1] >> 16) as i16];
        Ok(Self { kinds, standing })
    }
}

/// The weeks each kind takes to come, which the save keeps beside the
/// program's table (0x45 u16 the loader copies to `0x890198 + i · 0x1c`).
pub fn delivery_weeks(records: &Records) -> Vec<i16> {
    records
        .block("local_a8")
        .map(|b| b.chunks_exact(2).map(|w| i16::from_le_bytes([w[0], w[1]])).collect())
        .unwrap_or_default()
}

/// The new season's weeks of delivery (`FUN_00613f70`): every kind gets
/// one to four weeks by a draw below 4 — sixty-two of them, the seven
/// whose table word at +0x14 carries the high bit (`DAT_00890194`)
/// standing at one week without a draw. `FUN_00614477`, `FUN_006753f4`
/// and `FUN_006815cf`, which follow in the original, draw nothing.
pub fn open_weeks(records: &mut Records, tables: &MerchandiseTables, random: &mut crate::random::Random) {
    let weeks: Vec<i16> = tables
        .kinds
        .iter()
        .take(KINDS)
        .map(|k| if k.weeks_fixed { 1 } else { random.below(4) as i16 + 1 })
        .collect();
    let Some(block) = records.block_mut("local_a8") else { return };
    for (n, w) in weeks.into_iter().enumerate() {
        let at = n * 2;
        if at + 2 > block.len() {
            break;
        }
        block[at..at + 2].copy_from_slice(&w.to_le_bytes());
    }
}

/// The kinds the licence's day takes off (`FUN_00613f1c`).
const SEASON_KINDS: [usize; 5] = [0x20, 0x21, 0x22, 0x23, 0x3e];
/// The range's bits those kinds want, cleared with them.
const SEASON_BITS: u16 = 0x1f;

/// The licence's day takes the season's articles off all four human
/// slots' ranges (`FUN_006144ad` behind [`crate::licence::verdict`]:
/// `FUN_00613f1c` on each range at `0xa32880`): the five bits at +0xc94
/// cleared, and an article of each of the kinds 0x20 to 0x23 and 0x3e
/// given up ([`Range::give_up`]).
pub fn licence_day(records: &mut Records, tables: &MerchandiseTables) {
    for slot in 0..4 {
        let Some(block) = records.block(&block_name(slot)) else { continue };
        let mut range = Range(block.to_vec());
        range.put_i16(BITS, (range.i16_(BITS) as u16 & !SEASON_BITS) as i16);
        for kind in SEASON_KINDS {
            range.give_up(tables, kind);
        }
        range.write(records, slot);
    }
}

/// A copy of a human club's range.
#[derive(Clone, Debug)]
pub struct Range(Vec<u8>);

/// An article of the range, by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Article {
    pub place: usize,
    pub kind: usize,
    pub markup: i16,
    pub stock: i32,
    /// Ordered, in all the weeks to come.
    pub ordered: i32,
    pub sold: i32,
    pub taken: i32,
    pub excluded: bool,
}

impl Range {
    /// The range of the club's human slot (`FUN_00614089`); none for a
    /// club without one.
    pub fn of(records: &Records, team: &Team) -> Option<Self> {
        let slot = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4)?;
        records.block(&block_name(slot)).map(|b| Self(b.to_vec()))
    }

    /// Writes it back to the club's slot (`FUN_0061412d`).
    pub fn write(&self, records: &mut Records, slot: usize) {
        if let Some(block) = records.block_mut(&block_name(slot)) {
            let n = block.len().min(self.0.len());
            block[..n].copy_from_slice(&self.0[..n]);
        }
    }

    fn i32_(&self, at: usize) -> i32 {
        self.0.get(at..at + 4).map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()))
    }

    fn i16_(&self, at: usize) -> i16 {
        self.0.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    }

    fn put_i32(&mut self, at: usize, v: i32) {
        if let Some(b) = self.0.get_mut(at..at + 4) {
            b.copy_from_slice(&v.to_le_bytes());
        }
    }

    fn put_i16(&mut self, at: usize, v: i16) {
        if let Some(b) = self.0.get_mut(at..at + 2) {
            b.copy_from_slice(&v.to_le_bytes());
        }
    }

    fn text(&self, (at, len): (usize, usize)) -> String {
        let bytes = self.0.get(at..at + len).unwrap_or_default();
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        a3_files::sav::cp1252(&bytes[..end])
    }

    /// Writes `text` into the field as the game's own Windows-1252 bytes,
    /// nought-ended and cut to the field's room (a character the code
    /// page lacks becomes `?`).
    fn put_text(&mut self, (at, len): (usize, usize), text: &str) {
        let Some(field) = self.0.get_mut(at..at + len) else { return };
        field.fill(0);
        for (b, c) in field[..len - 1].iter_mut().zip(text.chars()) {
            *b = a3_files::bitmap_font::to_cp1252(c).unwrap_or(b'?');
        }
    }

    pub fn article(&self, place: usize) -> Option<Article> {
        let at = place * ARTICLE;
        if place >= ARTICLES || self.0.get(at + ACTIVE).copied().unwrap_or(0) == 0 {
            return None;
        }
        let ordered = (0..4).fold(0i32, |s, w| s.wrapping_add(self.i32_(at + ORDERED + 4 * w)));
        Some(Article {
            place,
            kind: usize::try_from(self.i16_(at + KIND)).unwrap_or(0),
            markup: self.i16_(at + MARKUP),
            stock: self.i32_(at + STOCK),
            ordered,
            sold: self.i32_(at + SOLD),
            taken: self.i32_(at + TAKEN),
            excluded: self.0[at + EXCLUDED] != 0,
        })
    }

    /// Whether any article of the range has pieces in stock or on order
    /// in any of the four weeks (`FUN_00610e48`).
    pub fn has_goods(&self) -> bool {
        (0..ARTICLES).any(|place| {
            let at = place * ARTICLE;
            self.0.get(at + ACTIVE).is_some_and(|&b| b != 0)
                && ((0..4).any(|w| self.i32_(at + ORDERED + 4 * w) != 0) || self.i32_(at + STOCK) != 0)
        })
    }

    /// The place of the range's first article of a kind (`FUN_0061201f`).
    pub fn place_of(&self, kind: i16) -> Option<usize> {
        (0..ARTICLES).find(|&p| self.0.get(p * ARTICLE + ACTIVE).is_some_and(|&b| b != 0) && self.i16_(p * ARTICLE + KIND) == kind)
    }

    /// The pieces of a place in stock (its +0xc).
    pub fn stock(&self, place: usize) -> i32 {
        self.i32_(place * ARTICLE + STOCK)
    }

    pub fn set_stock(&mut self, place: usize, pieces: i32) {
        self.put_i32(place * ARTICLE + STOCK, pieces);
    }

    /// Every place's stock gone, in the range or not (the fire of
    /// `FUN_006571ff`); what it held, summed as the original does.
    pub fn burn(&mut self) -> i32 {
        let mut burnt = 0i32;
        for place in 0..ARTICLES {
            let at = place * ARTICLE + STOCK;
            burnt = burnt.wrapping_add(self.i32_(at));
            self.put_i32(at, 0);
        }
        burnt
    }

    /// The sales of the ten weeks before, the oldest first and last week's
    /// at the end, as the article's chart draws them.
    pub fn sales(&self, place: usize) -> [i32; 10] {
        let at = place * ARTICLE;
        let mut weeks = [0; 10];
        for (w, v) in weeks.iter_mut().take(PAST_WEEKS).enumerate() {
            *v = self.i32_(at + PAST_SALES + 4 * w);
        }
        weeks[PAST_WEEKS] = self.i32_(at + SOLD);
        weeks
    }

    /// The article's dialog's OK (`0x49b9c9`): its markup and whether it is
    /// left out of buying them all.
    pub fn set_article(&mut self, place: usize, markup: i16, excluded: bool) {
        let at = place * ARTICLE;
        if let Some(b) = self.0.get_mut(at + MARKUP..at + MARKUP + 2) {
            b.copy_from_slice(&markup.to_le_bytes());
        }
        if let Some(b) = self.0.get_mut(at + EXCLUDED) {
            *b = excluded.into();
        }
    }

    /// Gives an article of a kind up (`FUN_006112a9`): a fixed kind stays;
    /// otherwise the first article of the kind leaves the range, which
    /// marks the kind as given up. Whether one left.
    pub fn give_up(&mut self, tables: &MerchandiseTables, kind: usize) -> bool {
        if tables.kinds.get(kind).is_some_and(|k| k.fixed == 1) {
            return false;
        }
        let Some(a) = self.articles().into_iter().find(|a| a.kind == kind) else { return false };
        if let Some(b) = self.0.get_mut(GIVEN_UP + kind) {
            *b = 2;
        }
        self.0[a.place * ARTICLE + ACTIVE] = 0;
        true
    }

    /// Takes an offered kind into the range (`FUN_00610ed0`, the
    /// marketing window's OK): a kind already in the range changes
    /// nothing; else the first free place gets a new article — empty
    /// apart from its kind, at no markup, its popularity the table
    /// record of the *place* (+0x12 where its +0x10 is 1 — the original
    /// indexes the table by the place, not the kind) or five, with the
    /// kind's flag's ladder over it — and the range marks the kind as
    /// not given up. None when the kind is duplicate or no place free
    /// (the original's 100-up and 0xffff answers, which only its
    /// caller's alert for the fortieth article reads).
    pub fn take(&mut self, records: &Records, tables: &MerchandiseTables, kind: usize, stock: i32) -> Option<usize> {
        if self.place_of(i16::try_from(kind).ok()?).is_some() {
            return None;
        }
        let place = (0..ARTICLES).find(|&p| self.0[p * ARTICLE + ACTIVE] == 0)?;
        let at = place * ARTICLE;
        self.0[at..at + ARTICLE].fill(0);
        self.0[at + ACTIVE] = 1;
        self.put_i16(at + KIND, i16::try_from(kind).unwrap_or(-1));
        let base = tables.kinds.get(place).filter(|k| k.fixed == 1).map_or(5, |k| k.pop as i16);
        let flags = tables.kinds.get(kind).map_or(0, |k| k.flags);
        let mut pop = if flags & POP_FIFTEEN != 0 {
            0xf
        } else if flags & POP_ONE != 0 {
            1
        } else {
            base
        };
        for (bit, value) in POP_BY_BITS {
            if flags & bit != 0 {
                pop = value;
            }
        }
        if flags & POP_BY_SELECTIONS != 0 {
            // `FUN_0063dd1c`, `FUN_00638335` and the four `FUN_0071812e`
            // reads count the selections the club's country's teams stand
            // for — the bits 0 to 3 of the team's word at +0x80, of the
            // country and number the range itself keeps at +0xc80/+0xc82.
            let country = self.i16_(0xc80) as u16;
            let number = self.i16_(0xc82) as u16;
            let word = records
                .team(country, number)
                .map_or(0, |t| i16::from_le_bytes([t.bytes()[0x60], t.bytes()[0x61]]));
            pop = (0..4).filter(|b| word & (1 << b) != 0).count() as i16 * 8 + 0x14;
        }
        self.put_i16(at + POPULARITY, pop);
        self.put_i32(at + STOCK, stock);
        if let Some(b) = self.0.get_mut(GIVEN_UP + kind) {
            *b = 2;
        }
        Some(place)
    }

    /// The week's sales of every article move on (`FUN_00611336`): the
    /// nine weeks of sales before shift one on, last week's stands behind
    /// them, and the article begins the new week with nothing sold or
    /// taken.
    pub fn clear_week(&mut self) {
        for place in 0..ARTICLES {
            let at = place * ARTICLE;
            if self.0[at + ACTIVE] == 0 {
                continue;
            }
            for w in 0..PAST_WEEKS {
                self.put_i32(at + HISTORY + 4 * w, self.i32_(at + PAST_SALES + 4 * w));
            }
            self.put_i32(at + PAST_WEEK_SOLD, self.i32_(at + SOLD));
            self.put_i32(at + SOLD, 0);
            self.put_i32(at + TAKEN, 0);
        }
    }

    /// The marketing man's offer of a new kind this week (+0xc96), at
    /// nought or more when one stands — `FOUND_ALONE`'s bit telling the
    /// window to say the club found it without the man.
    pub fn offer(&self) -> i16 {
        self.i16_(PROPOSED)
    }

    /// The window's answer, either way, ends the offer (-1).
    pub fn end_offer(&mut self) {
        self.put_i16(PROPOSED, -1);
    }

    /// The articles in the range, by their places.
    pub fn articles(&self) -> Vec<Article> {
        (0..ARTICLES).filter_map(|p| self.article(p)).collect()
    }

    pub fn buyer(&self) -> bool {
        self.i32_(BUYER) != 0
    }

    pub fn marketing(&self) -> bool {
        self.i32_(MARKETING) != 0
    }

    pub fn set_buyer(&mut self, on: bool) {
        self.put_i32(BUYER, on.into());
    }

    pub fn set_marketing(&mut self, on: bool) {
        self.put_i32(MARKETING, on.into());
    }

    /// What the stock was worth when the season began (+0xc90).
    pub fn stock_value_at_start(&self) -> i32 {
        self.i32_(STOCK_VALUE_AT_START)
    }

    pub fn fans_discount(&self) -> i16 {
        self.i16_(FANS_DISCOUNT)
    }

    pub fn set_fans_discount(&mut self, discount: i16) {
        if let Some(b) = self.0.get_mut(FANS_DISCOUNT..FANS_DISCOUNT + 2) {
            b.copy_from_slice(&discount.to_le_bytes());
        }
    }

    /// The two bytes the club object holds at +0xc89 and +0xc8c, each
    /// read as one: the byte behind the marketing man's flag (his hire
    /// is a whole i32 at +0xc88, which never sets it) and the low byte
    /// of the fans' discount.  Training day event 102's code 20 wants
    /// one of them set.
    pub fn marketing_or_discount_set(&self) -> bool {
        self.0.get(0xc89).is_some_and(|&b| b != 0)
            || self.0.get(FANS_DISCOUNT).is_some_and(|&b| b != 0)
    }

    /// What a piece sells at, in cents (`FUN_00610a99`): the kind's price
    /// with the article's markup and the fans' discount, cut down to
    /// 50 cents, below 100 € to a euro, and from there to ten euros.
    pub fn price(&self, tables: &MerchandiseTables, article: &Article) -> i32 {
        let sold_at = tables.kinds.get(article.kind).map_or(0, |k| k.sold_at);
        let mut v = f64::from(sold_at);
        v *= f64::from(i32::from(article.markup) + 100) / 100.0;
        v *= f64::from(100 - i32::from(self.fans_discount())) / 100.0;
        let unit = if v < 1000.0 {
            50
        } else if v < 10000.0 {
            100
        } else {
            1000
        };
        v as i32 / unit * unit
    }

    /// An article's name (`FUN_0061069a`): the kind's text, its `%1` …
    /// `%7` filled — the goalkeeper's name, the club's short name, the
    /// rival's, the other name, and half the years since 1993, from 1 to 5,
    /// by the season's year; `%3` and `%6` stay empty.
    pub fn name(&self, text: &str, club: &str, rival: &str, year: u16) -> String {
        if !text.contains('%') {
            return text.to_owned();
        }
        let named = |set: usize, name| if self.i16_(set) != 0 { self.text(name) } else { String::new() };
        let mut out = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            let Some(n) = chars.peek().filter(|_| c == '%').and_then(|d| d.to_digit(10)) else {
                out.push(c);
                continue;
            };
            chars.next();
            match n {
                1 => out.push_str(&named(KEEPER_SET, KEEPER_NAME)),
                2 => out.push_str(club),
                4 => out.push_str(rival),
                5 => out.push_str(&named(OTHER_SET, OTHER_NAME)),
                7 => out.push_str(&((i32::from(year) - 1993) / 2).clamp(1, 5).to_string()),
                _ => {}
            }
        }
        out
    }

    /// Orders `pieces` of an article (`FUN_0061157e`): no more than the
    /// article may hold, at the kind's price less the order's rebate,
    /// booked as merchandise bought; the pieces come in the weeks the kind
    /// takes. Returns what it cost.
    pub fn order(
        &mut self,
        tables: &MerchandiseTables,
        weeks: &[i16],
        place: usize,
        pieces: i32,
    ) -> Option<i32> {
        let article = self.article(place)?;
        let held = article.stock.wrapping_add(article.ordered);
        let pieces = if held.wrapping_add(pieces) > MOST_PIECES { MOST_PIECES - held } else { pieces };
        if pieces < 0 {
            return None;
        }
        let bought_at = tables.kinds.get(article.kind).map_or(0, |k| k.bought_at);
        let cost = f64::from(bought_at) * f64::from(pieces) / 100.0;
        let cost = f64::from(100 - rebate(pieces)) / 100.0 * cost;
        let week = usize::try_from(weeks.get(article.kind).copied().unwrap_or(1)).unwrap_or(0);
        let at = place * ARTICLE + STOCK + 4 * week;
        self.put_i32(at, self.i32_(at).wrapping_add(pieces));
        Some(cost as i32)
    }

    /// Orders `pieces` of every article not given up (`FUN_00611510`);
    /// returns what it all cost.
    pub fn order_all(&mut self, tables: &MerchandiseTables, weeks: &[i16], pieces: i32) -> i32 {
        let open: Vec<usize> =
            (0..ARTICLES).filter(|&p| self.0.get(p * ARTICLE + 1) == Some(&0)).collect();
        open.into_iter()
            .filter_map(|p| self.order(tables, weeks, p, pieces))
            .fold(0, i32::wrapping_add)
    }

    /// How many places of the copy stand used (`FUN_00610df3`).
    pub fn used(&self) -> usize {
        (0..ARTICLES)
            .filter(|&p| self.0.get(p * ARTICLE + ACTIVE).is_some_and(|&b| b != 0))
            .count()
    }

    /// The scarves window's order of a kind (`FUN_006114ac`): when the
    /// range has no article of it yet the kind is taken with empty stock
    /// first, and `pieces` are ordered then. Returns what they cost.
    pub fn order_kind(
        &mut self,
        records: &Records,
        tables: &MerchandiseTables,
        weeks: &[i16],
        kind: usize,
        pieces: i32,
    ) -> Option<i32> {
        let place = match self.place_of(i16::try_from(kind).ok()?) {
            Some(place) => place,
            None => self.take(records, tables, kind, 0)?,
        };
        self.order(tables, weeks, place, pieces)
    }
}

/// The prices an article may be sold at (`FUN_0049d381`): from the
/// kind's price less half, a percent at a time to half as much again,
/// each price cut to its unit (`FUN_00610a29`), with the first markup
/// that gives it.
pub fn price_steps(sold_at: i32) -> Vec<(i32, i16)> {
    let price = |m: i16| {
        let v = (f64::from(sold_at) * (f64::from(m) + 100.0) / 100.0) as i32;
        let unit = if v < 1000 {
            50
        } else if v < 10000 {
            100
        } else {
            1000
        };
        v / unit * unit
    };
    let mut steps = vec![(price(-50), -50)];
    for m in -49..=50 {
        let p = price(m);
        if steps.last().is_some_and(|&(last, _)| last != p) {
            steps.push((p, m));
        }
    }
    steps
}

/// The scale of an article's chart (`FUN_0049d9b8`): the power of ten
/// above the best week (`ftol(log10(best) + 1.0)`), or a fifth, quarter
/// or half of it where the best is no more.
pub fn chart_scale(best: i32) -> i32 {
    let d = 10f64.powi((f64::from(best).log10() + 1.0) as i32) as i32;
    if best <= d / 5 {
        d / 5
    } else if best <= d / 4 {
        d / 4
    } else if best <= d / 2 {
        d / 2
    } else {
        d
    }
}

/// The rebate on an order of so many pieces, in percent; a small order
/// costs more (`FUN_006109d5`).
pub fn rebate(pieces: i32) -> i32 {
    match pieces {
        ..100 => -20,
        100..500 => -10,
        500..1000 => 0,
        1000..10000 => 10,
        10000..100000 => 20,
        _ => 30,
    }
}

/// What a man newly hired costs for the rest of the season
/// (`FUN_00620d09`): his yearly wage by the months still to come.
pub fn rest_of_season(wage: i32, months_left: u8) -> i32 {
    if months_left == 0 { 0 } else { (f64::from(months_left) * (f64::from(wage) / 12.0)) as i32 }
}

/// The fixed articles, the first four places of every range.
const FIXED: usize = 4;
/// The club's fans the sales start from (club object +0x9e4, the human
/// club's extra data +0x89c), its credit class (+0xec, team +0x11c) and
/// its takings from merchandise (+0x30c).
const FANS: usize = 0x89c;
const CREDIT_CLASS: usize = 0x11c;
const MERCHANDISE_TAKEN: usize = 0x30c + crate::finances::CLUB_TO_TEAM;

/// What a sales day's fixed articles leave for the rest of it: the shirts
/// sold, which the squad's names share (the place 0's pieces,
/// `local_1f8`), the day's demand (`local_1c4`) and the fixed articles'
/// takings in cents (`local_484`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixedSold {
    pub shirts: i32,
    pub demand: f64,
    pub taken: f64,
}

impl Range {
    fn i16_put(&mut self, at: usize, v: i16) {
        if let Some(b) = self.0.get_mut(at..at + 2) {
            b.copy_from_slice(&v.to_le_bytes());
        }
    }

    /// How much the fans like the article of a place (+8).
    pub fn popularity(&self, place: usize) -> i16 {
        self.i16_(place * ARTICLE + POPULARITY)
    }

    /// The four fixed articles' sales of a sales day (`FUN_006120e1` up
    /// to club +0x30c): three times two of them drawn trade a point of
    /// popularity; the demand is the fans and ten, over the first twelve
    /// days of the game cut or raised by a draw, three times in the first
    /// credit class, twice up to the third, else half as much again, a
    /// tenth more with a fan shop and a twentieth more with two, over
    /// 2080, and halved on the first weekday or above ten. Each article
    /// sells its popularity less half its markup times that and 90 to 110
    /// hundredths drawn, a surcharge drawing up to its root more below
    /// itself, at most its stock, at its price; what it takes in cents
    /// comes back.
    pub fn sell_fixed(
        &mut self,
        tables: &MerchandiseTables,
        fans: i32,
        credit_class: u8,
        fan_shops: i16,
        day: i16,
        weekday: i16,
        random: &mut crate::random::Random,
    ) -> (FixedSold, f64) {
        for _ in 0..3 {
            let up = random.below(4) as usize;
            let down = random.below(4) as usize;
            if self.popularity(up) < 0x50 && 5 < self.popularity(down) {
                self.i16_put(up * ARTICLE + POPULARITY, self.popularity(up).wrapping_add(1));
                self.i16_put(down * ARTICLE + POPULARITY, self.popularity(down).wrapping_sub(1));
            }
        }
        // `_DAT_008913a4` is a constant one, 0x80e1c0 ten.
        let mut demand = f64::from(fans) * 1.0 + 10.0;
        let ramp = |random: &mut crate::random::Random, n: u32, from: i32, up: bool| {
            let r = random.below(n) as i32;
            f64::from(if up { r + from } else { from - r }) / 100.0
        };
        if day < 3 {
            demand *= ramp(random, 0x15, 0x50, false);
        } else if day < 5 {
            demand *= ramp(random, 0x10, 0x55, false);
        } else if day < 7 {
            demand *= ramp(random, 0xb, 0x5a, false);
        } else if day < 9 {
            demand *= ramp(random, 6, 0x5f, false);
        } else if day < 0xb {
            demand *= ramp(random, 6, 100, true);
        } else if day < 0xd {
            demand *= ramp(random, 0x14, 100, true);
        }
        demand = match credit_class {
            0 => demand * 3.0,
            1 | 2 => demand + demand,
            _ => demand / 2.0 * 3.0,
        };
        if 0 < fan_shops {
            demand = demand / 10.0 + demand;
        }
        if 1 < fan_shops {
            demand = demand / 20.0 + demand;
        }
        demand /= 2080.0;
        // the x87's compare: a NaN or ten itself keeps the demand whole
        if weekday < 4 || demand > 10.0 {
            demand /= 2.0;
        }
        let mut taken_all = 0.0f64;
        let mut shirts = 0;
        for place in 0..FIXED {
            let at = place * ARTICLE;
            let markup = self.i16_(at + MARKUP);
            let base = (i32::from(self.popularity(place)) - i32::from(markup) / 2).max(0);
            let wanted = f64::from(base) * demand;
            let r = random.below(0x15) as i32 + 0x5a;
            let mut sold = f64::from(crate::tickets::ftol(f64::from(r) / 100.0 * wanted));
            if markup < 0 && sold < f64::from(-i32::from(markup)) {
                let most = crate::tickets::ftol(f64::from(-i32::from(markup)).sqrt() + 1.0);
                sold += f64::from(random.below(most as u32));
            }
            let stock = self.i32_(at + STOCK);
            if f64::from(stock) < sold {
                sold = f64::from(stock);
            }
            let article = Article {
                place,
                kind: usize::try_from(self.i16_(at + KIND)).unwrap_or(0),
                markup,
                stock,
                ordered: 0,
                sold: 0,
                taken: 0,
                excluded: false,
            };
            let price = self.price(tables, &article);
            let taken = crate::tickets::ftol(f64::from(price) * sold / 100.0);
            taken_all += f64::from(taken);
            self.put_i32(at + STOCK, crate::tickets::ftol(f64::from(stock) - sold));
            self.put_i32(at + SOLD, crate::tickets::ftol(f64::from(self.i32_(at + SOLD)) + sold));
            self.put_i32(at + TAKEN, self.i32_(at + TAKEN).wrapping_add(taken));
            if place == 0 {
                shirts = crate::tickets::ftol(sold);
            }
        }
        (FixedSold { shirts, demand, taken: taken_all }, taken_all)
    }

    /// The other articles' sales of a sales day (the bottom of
    /// `FUN_006120e1`), places 4 to 39 that are set: the popularity less
    /// a quarter of the markup, doubled ahead of the season's goal and
    /// halved behind it (`FUN_00775fa0`, `goal`) for a kind of that flag,
    /// nought out of its months, without the range's bit or without the
    /// man its name stands for (`FUN_006968c4`, `in_club`); then the
    /// fixed articles' demand times 90 to 110 hundredths and half the
    /// fans' discount drawn, a surcharge's root more, at most the stock,
    /// at its price (`FUN_00610a99`). After the third weekday an article
    /// in stock or sold drifts: a draw of 100 (of 60 before April and
    /// none in April for a seasonal kind) under 40 loses one point, three
    /// from ten, under 65 gains one, three from eleven, within 0 and 50.
    /// On an even day the standing kinds give their age's moves and the
    /// age grows to 0x68. The takings and each even day's moves return.
    pub fn sell_others(
        &mut self,
        tables: &MerchandiseTables,
        sales: Sales,
        in_club: impl Fn(u16) -> bool,
        random: &mut crate::random::Random,
    ) -> (i32, Vec<[i32; 3]>) {
        let mut taken_all = 0i32;
        let mut moves = Vec::new();
        let discount = i32::from(self.fans_discount());
        for place in FIXED..ARTICLES {
            let at = place * ARTICLE;
            if self.0.get(at + ACTIVE).is_none_or(|&b| b == 0) {
                continue;
            }
            let markup = self.i16_(at + MARKUP);
            let kind = self.i16_(at + KIND);
            let flags = usize::try_from(kind).ok().and_then(|k| tables.kinds.get(k)).map_or(0, |k| k.flags);
            let mut base = (i32::from(self.popularity(place)) - i32::from(markup) / 4).max(0);
            if flags & BY_GOAL != 0 {
                if 0 < sales.goal {
                    base <<= 1;
                } else if sales.goal < 0 {
                    base /= 2;
                }
            }
            if flags & WINTER != 0 && sales.month != 11 && sales.month != 12 {
                base = 0;
            }
            if flags & SPRING != 0 && sales.month != 3 && sales.month != 4 {
                base = 0;
            }
            let bits = self.0.get(BITS..BITS + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            for (flag, bit) in NEEDS_BITS {
                if flags & flag != 0 && bits & bit == 0 {
                    base = 0;
                }
            }
            let man = if flags & KEEPER_MAN != 0 {
                Some(KEEPER_SET)
            } else if flags & OTHER_MAN != 0 {
                Some(OTHER_SET)
            } else {
                None
            };
            if man.is_some_and(|set| !in_club(self.i16_(set) as u16)) {
                base = 0;
            }
            let article = Article {
                place,
                kind: usize::try_from(kind).unwrap_or(0),
                markup,
                stock: self.i32_(at + STOCK),
                ordered: 0,
                sold: 0,
                taken: 0,
                excluded: false,
            };
            let price = f64::from(self.price(tables, &article));
            let wanted = f64::from(base) * sales.demand;
            // the draw with half the discount, read as an unsigned dword
            let r = (random.below(0x15) as i32).wrapping_add(discount / 2).wrapping_add(0x5a);
            let mut sold = crate::tickets::ftol(f64::from(r as u32) / 100.0 * wanted);
            if markup < 0 && sold < -i32::from(markup) {
                let most = crate::tickets::ftol(f64::from(-i32::from(markup)).sqrt() + 1.0);
                sold = sold.wrapping_add(random.below(most as u32) as i32);
            }
            let stock = self.i32_(at + STOCK);
            if stock < sold {
                sold = stock;
            }
            self.put_i32(at + STOCK, stock.wrapping_sub(sold));
            self.put_i32(at + SOLD, self.i32_(at + SOLD).wrapping_add(sold));
            let taken = crate::tickets::ftol(f64::from(sold) * price / 100.0);
            taken_all = taken_all.wrapping_add(taken);
            self.put_i32(at + TAKEN, self.i32_(at + TAKEN).wrapping_add(taken));
            if 3 < sales.weekday && (0 < self.i32_(at + SOLD) || 0 < self.i32_(at + STOCK)) {
                let mut r = random.below(0x64) as i32;
                if flags & SEASONAL != 0 {
                    if sales.month < 4 {
                        r = random.below(0x3c) as i32;
                    } else if sales.month < 5 {
                        r = 0;
                    }
                }
                let p = self.popularity(place);
                let p = if r < 0x28 {
                    p - if p < 10 { 1 } else { 3 }
                } else if r < 0x41 {
                    p + if p < 0xb { 1 } else { 3 }
                } else {
                    p
                };
                self.i16_put(at + POPULARITY, p.clamp(0, 0x32));
            }
            if sales.day % 2 == 0 {
                let age = self.i16_(at + AGE);
                let by = MOVES.map(|f| {
                    let k = usize::try_from(age).ok().filter(|&a| a < 4 && flags & f != 0);
                    k.map_or(0, |k| i32::from(tables.standing[k]))
                });
                moves.push(by);
                self.i16_put(at + AGE, age.wrapping_add(1).min(AGE_MOST));
            }
        }
        (taken_all, moves)
    }
}

/// What a sales day's other articles go by: the fixed ones' demand, the
/// goal's sign (`FUN_00775fa0`: the places ahead of the season's goal,
/// else those short of it, negative), the month (`_DAT_00b5cbdc`), the
/// game's day (`DAT_00b5cbd4`) and the weekday.
#[derive(Clone, Copy, Debug)]
pub struct Sales {
    pub demand: f64,
    pub goal: i32,
    pub month: i16,
    pub day: i16,
    pub weekday: i16,
}

/// The club's takings by sales day, for its human slot (club object
/// +0x0b5): a count and fifty dwords at `DAT_00a5a3a8` + slot × 0x2940.
const TAKINGS_COUNT: usize = 0xa5a3a8 - EXTRA_BASE;
const TAKINGS_ROWS: usize = 0x32;
const EXTRA_BASE: usize = 0xa58078;

/// A human club's other articles sold on a sales day (the bottom of
/// `FUN_006120e1`, after the shirts' names): their takings join club
/// +0x30c, each even day's moves go to its trainer and manager
/// (`FUN_00418065`); a club with a human manager (+0x8b) keeps the fixed
/// articles' takings among its last fifty (`FUN_00633ed4`) and, by a
/// draw of 100 under the fans' discount, his fans like him one more
/// (`FUN_00418394(0, 1, 0)`). The other articles' takings return.
pub fn sales_day_others(
    records: &mut Records,
    tables: &MerchandiseTables,
    league: &crate::league::LeagueTables,
    country: u16,
    number: u16,
    fixed: FixedSold,
    weekday: i16,
    random: &mut crate::random::Random,
) -> Option<i32> {
    let team = records.team(country, number)?;
    let slot = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4)?;
    let reached = crate::league::goal_reached(records, league, team);
    let goal = if 0 < reached { reached } else { -crate::league::goal_missing(records, league, team) };
    let goal = i32::from(goal as i16);
    let squad = team.players();
    let club = (team.country(), i16::from(team.number()));
    let sales = Sales {
        demand: fixed.demand,
        goal,
        month: records.globals.get::<i16>(0xb5cbdc),
        day: records.globals.day() as i16,
        weekday,
    };
    let mut range = Range::of(records, team)?;
    let (taken, moves) = range.sell_others(tables, sales, |id| id != 0 && squad.contains(&id), random);
    range.write(records, slot);
    for by in moves {
        crate::exhibition::move_standing(records, club, by, 0);
    }
    let team = records.team_mut(country, number)?;
    team.put::<i32>(MERCHANDISE_TAKEN, team.get::<i32>(MERCHANDISE_TAKEN).wrapping_add(taken));
    let manager = team.humans()[1];
    if manager == 0 {
        return Some(taken);
    }
    if let Some(extra) = records.extras.get_mut(slot) {
        let count = extra.get::<i16>(TAKINGS_COUNT);
        let row = |k: usize| TAKINGS_COUNT + 4 + 4 * k;
        let value = crate::tickets::ftol(fixed.taken);
        if usize::try_from(count).is_ok_and(|c| c == TAKINGS_ROWS) {
            for k in 0..TAKINGS_ROWS - 1 {
                let v = extra.get::<i32>(row(k + 1));
                extra.put::<i32>(row(k), v);
            }
            extra.put::<i32>(row(TAKINGS_ROWS - 1), value);
        } else if let Ok(c) = usize::try_from(count) {
            extra.put::<i32>(row(c), value);
            extra.put::<i16>(TAKINGS_COUNT, count + 1);
        }
    }
    let discount = Range::of(records, records.team(country, number)?)?.fans_discount();
    if (random.below(0x64) as u32) < i32::from(discount) as u32 {
        if let Some(m) = records.managers.get_mut(usize::from(manager) - 1) {
            let p = m.popularity();
            m.set_popularity([p[0], (i32::from(p[1]) + 1).clamp(0, 100) as u8, p[2]]);
        }
    }
    Some(taken)
}

/// The sales day of a human club (`FUN_0061429a`, from `FUN_0064f981`'s
/// second club loop on weekdays 1 and 4, 0x650383): for a club of a
/// human slot 1 to 4 (+0x11de) `FUN_006120e1` sells the fixed articles,
/// shares the shirts sold over the names and sells the other articles,
/// in that order; any other day or club draws nothing.
pub fn sales_day(
    records: &mut Records,
    tables: &MerchandiseTables,
    league: &crate::league::LeagueTables,
    (country, number): (u16, u16),
    weekday: i16,
    random: &mut crate::random::Random,
) {
    if weekday != 1 && weekday != 4 {
        return;
    }
    let Some(fixed) = sales_day_fixed(records, tables, country, number, weekday, random) else { return };
    share_shirts(records, country, number, fixed.shirts, random);
    sales_day_others(records, tables, league, country, number, fixed, weekday, random);
}

/// What the marketing man proposes this week (+0xc96: a kind, 0x100 more
/// when found without him, -1 none) and the last ten kinds he proposed
/// (+0xcd8, a byte each, the newest last).
const PROPOSED: usize = 0xc96;
const LAST_PROPOSED: usize = 0xcd8;
const LAST_PROPOSALS: usize = 10;
pub const FOUND_ALONE: i16 = 0x100;
/// The kinds' flags the proposals read (`DAT_00890194`): none to
/// propose; a rival's (club +0xf4, team +0x122) needed, and his short
/// name; the club's own short name; and a kind's fixed word (+0x10) at 1.
const NEVER_PROPOSED: u32 = 0x800_0000;
const RIVALS: u32 = 0x2000_0000;
const RIVAL_NAMED: u32 = 0x200_0000;
const OWN_NAMED: u32 = 0x400_0000;
const NEEDS_ANY_BITS: u32 = 0x3e00;
const FIXED_KIND: u16 = 1;
const RIVAL_AT: usize = 0x122;
/// A short name's kind (team +0x120), up to 2 (`FUN_0063e9f4`).
const NAME_KIND_AT: usize = 0x120;
const NAME_KIND_MOST: u8 = 2;
const NO_NAME: &str = "---";
/// The fan article agency's years (club +0x5a9): while it runs the club
/// makes no proposals.
const AGENCY_YEARS: usize = 0x5a9 + crate::finances::CLUB_TO_TEAM;
/// The merchandise bought (club +0x308).
const BOUGHT_AT: usize = 0x308 + crate::finances::CLUB_TO_TEAM;
/// The buyer's reorder: the sold pieces ten (a seasonal kind's five)
/// times over, up to the next of the sizes (`FUN_00610945`), at most
/// 100,000, once what is held is no more than the delivery weeks and
/// three of last week's sales.
const REORDER: [i32; 2] = [10, 5];
const REORDER_MOST: i32 = 100_000;
const SIZES: [i32; 7] = [100, 500, 1000, 10_000, 25_000, 50_000, 100_000];
const SIZE_TOP: i32 = 200_000;
/// The half week the scarves window waits for (`DAT_00b5cbd2` at
/// `FUN_00650b84`), the week's first day of the manager's turn.
pub const SCARVES_HALF_WEEK: u16 = 0x54;

/// Whether the scarves window may open for a club (`FUN_00650b84`): no
/// fan article agency running (club +0x5a9), and a place of its range
/// still free (`FUN_00610df3` below forty).
pub fn scarves_may_open(team: &Team, range: &Range) -> bool {
    team.get::<u8>(AGENCY_YEARS) == 0 && range.used() < ARTICLES
}

/// The order's size the buyer rounds up to (`FUN_00610945`).
fn order_size(pieces: i32) -> i32 {
    SIZES.iter().copied().find(|&s| pieces < s).unwrap_or(pieces.min(SIZE_TOP))
}

/// Whether a club's short name serves an article (`FUN_0063e9f4`,
/// `FUN_0063e8bd`): of a played country, a club with teams whose name has
/// three letters and is no "---", of a name kind up to 2.
fn named(records: &Records, country: u8, number: i16) -> bool {
    if !records.globals.played(i16::from(country)) || number < 0 || number >= records.countries.team_count(usize::from(country)) {
        return false;
    }
    records.team(u16::from(country), number as u16).is_some_and(|t| {
        let name = t.short_name();
        name.len() == 3 && t.get::<u8>(NAME_KIND_AT) <= NAME_KIND_MOST && name != NO_NAME
    })
}

/// A human club's merchandise week (`FUN_00614208`, from `FUN_0064e25b`'s
/// loop over the human clubs, a club of a human slot 1 to 4): the orders
/// move a week on (`FUN_006113f2`); a buyer orders anew what runs low
/// (`FUN_006116bc`); and the marketing man may propose a new kind
/// (`FUN_00611894`).
pub fn week(records: &mut Records, tables: &MerchandiseTables, (country, number): (u16, u16), random: &mut crate::random::Random) {
    let Some(team) = records.team(country, number) else { return };
    let Some(slot) = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4) else { return };
    let Some(mut range) = Range::of(records, team) else { return };
    let (agency, rival) = (team.get::<u8>(AGENCY_YEARS), team.get::<i8>(RIVAL_AT));
    let weeks = delivery_weeks(records);
    for place in 0..ARTICLES {
        let at = place * ARTICLE;
        if range.0[at + ACTIVE] == 0 {
            continue;
        }
        range.put_i32(at + STOCK, range.i32_(at + STOCK).wrapping_add(range.i32_(at + ORDERED)));
        for w in 0..3 {
            range.put_i32(at + ORDERED + 4 * w, range.i32_(at + ORDERED + 4 * (w + 1)));
        }
        range.put_i32(at + ORDERED + 12, 0);
    }
    let mut bought = 0i32;
    if range.buyer() {
        for place in 0..ARTICLES {
            let at = place * ARTICLE;
            if range.0[at + ACTIVE] == 0 || range.0[at + EXCLUDED] != 0 {
                continue;
            }
            let kind = usize::try_from(range.i16_(at + KIND)).unwrap_or(0);
            let held = (0..5).fold(0i32, |s, k| s.wrapping_add(range.i32_(at + STOCK + 4 * k)));
            let sold = range.i32_(at + SOLD);
            let wait = i32::from(weeks.get(kind).copied().unwrap_or(0));
            if held > (wait + 3).wrapping_mul(sold) {
                continue;
            }
            let seasonal = tables.kinds.get(kind).is_some_and(|k| k.flags & SEASONAL != 0);
            let pieces = order_size(sold.wrapping_mul(REORDER[usize::from(seasonal)])).min(REORDER_MOST);
            bought = bought.wrapping_add(range.order(tables, &weeks, place, pieces).unwrap_or(0));
        }
    }
    let proposed = if agency != 0 {
        -1
    } else if (0..ARTICLES).any(|p| range.0[p * ARTICLE + ACTIVE] == 0) {
        propose(records, tables, &mut range, (country as u8, number as i16), rival, random)
    } else {
        range.i16_(PROPOSED)
    };
    range.0[PROPOSED..PROPOSED + 2].copy_from_slice(&proposed.to_le_bytes());
    range.write(records, slot);
    if let Some(team) = records.team_mut(country, number) {
        team.put::<i32>(BOUGHT_AT, team.get::<i32>(BOUGHT_AT).wrapping_add(bought));
    }
}

/// A human club's articles close their week (`FUN_006141c0` →
/// `FUN_00611336`, in `FUN_0064e40f`'s loop over the human clubs). That
/// loop stands behind the turns and runs even under a load's hold, which
/// skips the week's block of [`week`]: a game saved in its turn has its
/// orders moved but not its sales, its turn still sees last week's sold
/// and taken, and the original loading it shifts the sales once, as the
/// round trip's saves of mid120 and cup145 show.
pub fn week_end(records: &mut Records, (country, number): (u16, u16)) {
    let Some(team) = records.team(country, number) else { return };
    let Some(slot) = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4) else { return };
    let Some(mut range) = Range::of(records, team) else { return };
    range.clear_week();
    range.write(records, slot);
}

/// The week's proposal (`FUN_00611894` with a free place): the marketing
/// man's, one week in fifteen (`FUN_00611b27`), from the kinds of the
/// season when there are, else the others; failing him one in thirty
/// among the others (`FUN_00611e04`). A kind proposed among the last ten
/// is none; a kind that carries the keeper's or another man's name takes
/// the club's best keeper or best man (`FUN_006a115b`), and none without.
fn propose(
    records: &Records,
    tables: &MerchandiseTables,
    range: &mut Range,
    club: (u8, i16),
    rival: i8,
    random: &mut crate::random::Random,
) -> i16 {
    let month = records.globals.date()[1];
    let given_up = |k: usize| range.0.get(GIVEN_UP + k).copied().unwrap_or(0) != 0;
    let open = |k: usize, kind: &Kind| kind.fixed != FIXED_KIND && kind.flags & NEVER_PROPOSED == 0 && !given_up(k);
    let mut proposed = -1i16;
    if range.marketing() && random.below(15) == 0 {
        let (mut seasonal, mut others) = (Vec::new(), Vec::new());
        for (k, kind) in tables.kinds.iter().enumerate().take(KINDS) {
            if !open(k, kind) {
                continue;
            }
            if kind.flags & RIVALS != 0 && (rival < 0 || (kind.flags & RIVAL_NAMED != 0 && !named(records, club.0, i16::from(rival)))) {
                continue;
            }
            if kind.flags & WINTER != 0 {
                if matches!(month, 10 | 11) {
                    seasonal.push(k as i16);
                }
            } else if kind.flags & SPRING != 0 {
                if matches!(month, 2 | 3) {
                    seasonal.push(k as i16);
                }
            } else if kind.flags & OWN_NAMED == 0 || named(records, club.0, club.1) {
                if kind.flags & NEEDS_ANY_BITS == 0 {
                    others.push(k as i16);
                }
            }
        }
        let from = if !seasonal.is_empty() { seasonal } else { others };
        if !from.is_empty() {
            proposed = from[random.below(from.len() as u32) as usize];
        }
    }
    if proposed < 0 && random.below(30) == 0 {
        let others: Vec<i16> = tables
            .kinds
            .iter()
            .enumerate()
            .take(KINDS)
            .filter(|&(k, kind)| {
                open(k, kind)
                    && (kind.flags & RIVALS == 0 || (rival >= 0 && named(records, club.0, i16::from(rival))))
                    && kind.flags & (WINTER | SPRING | NEEDS_ANY_BITS) == 0
                    && (kind.flags & OWN_NAMED == 0 || named(records, club.0, club.1))
            })
            .map(|(k, _)| k as i16)
            .collect();
        if !others.is_empty() {
            proposed = others[random.below(others.len() as u32) as usize] | FOUND_ALONE;
        }
    }
    if proposed < 0 {
        return proposed;
    }
    // `FUN_0061181c`: the byte ring compared with the whole word.
    let ring = &range.0[LAST_PROPOSED..LAST_PROPOSED + LAST_PROPOSALS];
    if ring.iter().any(|&b| i16::from(b) == proposed) {
        return proposed;
    }
    range.0.copy_within(LAST_PROPOSED + 1..LAST_PROPOSED + LAST_PROPOSALS, LAST_PROPOSED);
    range.0[LAST_PROPOSED + LAST_PROPOSALS - 1] = proposed as u8;
    let flags = tables.kinds.get((proposed & 0xff) as usize).map_or(0, |k| k.flags);
    let squad = records.team(u16::from(club.0), club.1 as u16).map_or_else(Vec::new, |t| t.players());
    let best = |keepers: bool| -> Option<u16> {
        let mut best = (0, 0u16);
        for &id in &squad {
            let Some(p) = records.player(id) else { continue };
            if keepers && p.positions()[0] != 1 {
                continue;
            }
            let s = crate::lineup::strength(&crate::load::player(records, p), crate::load::fitness(p), p.doping());
            if best.0 < s {
                best = (s, id);
            }
        }
        (best.1 != 0).then_some(best.1)
    };
    for (bit, set, name) in [(KEEPER_MAN, KEEPER_SET, KEEPER_NAME), (OTHER_MAN, OTHER_SET, OTHER_NAME)] {
        if flags & bit == 0 {
            continue;
        }
        let man = best(bit == KEEPER_MAN);
        range.0[set..set + 2].copy_from_slice(&man.unwrap_or(0).to_le_bytes());
        match man {
            Some(id) => {
                range.put_text(name, &records.known_as(id).unwrap_or_default());
            }
            None => return -1,
        }
    }
    proposed
}

/// A human club's fixed articles sold on a sales day (`FUN_006120e1` up
/// to club +0x30c, whose takings it raises). The shirts' sharing out
/// over the names follows in [`share_shirts`], the other articles in
/// [`sales_day_others`]; [`sales_day`] runs the three.
pub fn sales_day_fixed(
    records: &mut Records,
    tables: &MerchandiseTables,
    country: u16,
    number: u16,
    weekday: i16,
    random: &mut crate::random::Random,
) -> Option<FixedSold> {
    let team = records.team(country, number)?;
    let slot = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4)?;
    let mut range = Range::of(records, team)?;
    let credit_class = team.get::<u8>(CREDIT_CLASS);
    let fans = records.extras.get(slot).map_or(0, |e| e.get::<i32>(FANS));
    // `FUN_0069fa3b`: the shops of the club's cached grounds, none without
    let fan_shops = crate::grounds::Grounds::of(records, team.country(), i16::from(team.number()))
        .map_or(0, |g| g.fan_shops());
    let day = records.globals.day() as i16;
    let (sold, taken) = range.sell_fixed(tables, fans, credit_class, fan_shops, day, weekday, random);
    range.write(records, slot);
    let team = records.team_mut(country, number)?;
    // the takings read as unsigned (`fildll` of the dword and a nought)
    let before = team.get::<i32>(MERCHANDISE_TAKEN) as u32;
    team.put::<i32>(MERCHANDISE_TAKEN, crate::tickets::ftol(f64::from(before) + taken));
    Some(sold)
}

/// The human clubs' shirt sales by slot ([`Records::trikots`],
/// `DAT_00a51ea8`, 0x1b0 each): fifty rows of a player's number, a pad
/// and the shirts with his name sold, behind the object's 0x20 bytes the
/// save leaves out.
const SHIRT_ROWS: usize = 0x32;
const SHIRT_ROW: usize = 8;
/// A list's most men (`FUN_00614910`).
const LIST_MOST: usize = 0x32;
/// The keeper's main position; the scorers' first position above it
/// counted in a season's first matchdays (handle +0x3 over 8).
const KEEPER: u8 = 1;
const SCORER_FROM: u8 = 8;
/// The darling of the fans (flags +0x1b0, the handle's +0x20) and the
/// second trait word's bit of a man the young count with (+0x1ca, the
/// handle's +0x12).
const FAVOURITE: u32 = 0x10000;
const YOUNG_TRAIT: u16 = 0x1000;
const YOUNG_UNDER: i32 = 0x16;
const YOUNG_FORM_OVER: i32 = 0xc;
/// The matchdays below which the scorers count last season's goals.
const EARLY_MATCHDAYS: usize = 3;

/// One row more of a name's shirts (`FUN_00613fd6`): nothing for no man
/// or none; else onto his row, or the first empty one.
fn add_shirts(rows: &mut [u8], id: u16, shirts: i32) {
    if id == 0 || shirts <= 0 {
        return;
    }
    let mut free = None;
    for k in 0..SHIRT_ROWS {
        let at = k * SHIRT_ROW;
        let Some(row) = rows.get_mut(at..at + SHIRT_ROW) else { return };
        let who = u16::from_le_bytes([row[0], row[1]]);
        if who == id {
            let n = i32::from_le_bytes([row[4], row[5], row[6], row[7]]).wrapping_add(shirts);
            row[4..8].copy_from_slice(&n.to_le_bytes());
            return;
        }
        if who == 0 && free.is_none() {
            free = Some(at);
        }
    }
    if let Some(at) = free {
        rows[at..at + 2].copy_from_slice(&id.to_le_bytes());
        rows[at + 4..at + 8].copy_from_slice(&shirts.to_le_bytes());
    }
}

/// The season slot of a club's league among a player's goals by season
/// (`FUN_00677bdb`): the main country's by its level (`FUN_006755b8`, to
/// the second, England's to the third), a further country's its place
/// among them and four, any other nought.
pub(crate) fn goals_slot(records: &Records, country: u8, level: u8) -> usize {
    let country = i16::from(country);
    if country == records.globals.main_country() {
        return usize::from(level.min(if country == 0x10 { 3 } else { 2 }));
    }
    let count = records.globals.get::<i16>(0xb5cbae).max(0) as usize;
    (0..count.min(4))
        .find(|&k| records.globals.get::<i16>(0xb5cbb4 + 2 * k) == country)
        .map_or(0, |k| k + 4)
}

/// The shirts a sales day sold shared over the squad's names (the middle
/// of `FUN_006120e1`). Five groups take their share in hundredths: the
/// strongest outfield men (handle +0x2, all of the best, by their form
/// today and one), the fans' darlings, the five in best form, the young
/// (under 22 in form over 12, or of the trait), and the three best
/// scorers — in a league's first two matchdays the forwards by last
/// season's goals in it, else all by this season's. Thirty, twenty,
/// fifteen, ten and twenty, or without a darling forty, none, fifteen,
/// ten and thirty; a group without a man keeps its share, which with the
/// cents rounded off goes shirt by shirt to a man drawn of the squad.
/// The draws come back as how many shirts went by lot.
pub fn share_shirts(
    records: &mut Records,
    country: u16,
    number: u16,
    shirts: i32,
    random: &mut crate::random::Random,
) -> Option<i32> {
    let team = records.team(country, number)?;
    let slot = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4)?;
    let squad = team.players();
    let early = crate::league::matchdays(records, team) < EARLY_MATCHDAYS;
    let season = goals_slot(records, team.country(), team.level());
    let today = crate::free_agents::today(records);
    let (mut leaders, mut darlings, mut young) = (Vec::new(), Vec::new(), Vec::new());
    let push = |list: &mut Vec<(u16, i16)>, entry| {
        if list.len() < LIST_MOST {
            list.push(entry);
        }
    };
    let mut best = 0u8;
    // The five in form (`local_514`, `local_4e4`) and the three scorers
    // (`local_4bc`, `local_1f4`), as many entered as came in.
    let mut form_top = [0i16; 5];
    let mut form_ids = [0u16; 20];
    let mut form_count = 0i32;
    let mut goal_top = [0i32; 3];
    let mut goal_ids = [0u16; 20];
    let mut goal_count = 0i32;
    for &id in &squad {
        let Some(p) = records.player(id) else { continue };
        let form = crate::statistics::form_today(p) as i16;
        let [position, ..] = p.positions();
        if position != KEEPER {
            if best < p.strength() {
                best = p.strength();
                leaders.clear();
                push(&mut leaders, (id, form));
            } else if p.strength() == best {
                push(&mut leaders, (id, form));
            }
        }
        if p.flags() & FAVOURITE != 0 {
            push(&mut darlings, (id, form));
        }
        if form_top[4] < form {
            let mut k = 3i32;
            while k >= 0 && form_top[k as usize] < form {
                form_top[k as usize + 1] = form_top[k as usize];
                form_ids[k as usize + 1] = form_ids[k as usize];
                k -= 1;
            }
            form_top[(k + 1) as usize] = form;
            form_ids[(k + 1) as usize] = id;
            form_count += 1;
        }
        let age = today.map_or(0, |d| crate::statistics::age_on(p, d));
        if (age < YOUNG_UNDER && i32::from(form) > YOUNG_FORM_OVER) || p.traits()[1] & YOUNG_TRAIT != 0 {
            push(&mut young, (id, form));
        }
        let goals = if early {
            (position > SCORER_FROM).then(|| i32::from(p.career_goals().get(season).copied().unwrap_or(0)))
        } else {
            Some(i32::from(p.goals()[0]))
        };
        if let Some(goals) = goals.filter(|&g| goal_top[2] < g) {
            let mut k = 1i32;
            // The ids move down, but each count passed takes the new man's
            // own (0x612b52, 0x612c2a): his goals fill the top from his
            // place on, so only a better scorer gets in after him.
            while k >= 0 && goal_top[k as usize] < goals {
                goal_top[k as usize + 1] = goals;
                goal_ids[k as usize + 1] = goal_ids[k as usize];
                k -= 1;
            }
            goal_top[(k + 1) as usize] = goals;
            goal_ids[(k + 1) as usize] = id;
            goal_count += 1;
        }
    }
    let (mut p_leaders, mut p_darlings, p_form, p_young, mut p_scorers) = (30, 20, 15, 10, 20);
    if darlings.is_empty() {
        p_leaders += 10;
        p_scorers += 10;
        p_darlings = 0;
    }
    let share = |percent: i32| percent * shirts / 100;
    let (leaders_all, darlings_all, form_all, young_all, scorers_all) =
        (share(p_leaders), share(p_darlings), share(p_form), share(p_young), share(p_scorers));
    let mut rows = records.trikots.get(slot)?.rows().to_vec();
    let mut given = 0;
    if let Some((&(last, _), rest)) = leaders.split_last() {
        let weights = leaders.iter().fold(1i16, |t, &(_, f)| t.wrapping_add(f));
        let mut left = leaders_all;
        for &(id, form) in rest {
            let take = (leaders_all * i32::from(form) / i32::from(weights)).min(left);
            add_shirts(&mut rows, id, take);
            left -= take;
        }
        add_shirts(&mut rows, last, left);
        given += leaders_all;
    }
    if let Some((&(last, _), rest)) = darlings.split_last() {
        let n = darlings.len() as i32;
        let mut left = darlings_all;
        for &(id, _) in rest {
            let each = darlings_all / n;
            if left < each {
                left = 0;
            }
            add_shirts(&mut rows, id, each);
            left -= each;
        }
        add_shirts(&mut rows, last, left);
        given += darlings_all;
    }
    // The ids past the five read the zeroed rest of `local_4e4`; past the
    // twenty its neighbours, which hold no man's number the table takes.
    let id_of = |ids: &[u16; 20], k: i32| ids.get(k as usize).copied().unwrap_or(0);
    if 0 < form_count {
        let mut left = form_all;
        for k in 0..form_count - 1 {
            let mut take = form_all / form_count;
            if form_all % form_count < k {
                take += 1;
            }
            take = take.min(left);
            add_shirts(&mut rows, id_of(&form_ids, k), take);
            left -= take;
        }
        add_shirts(&mut rows, id_of(&form_ids, form_count - 1), left);
        given += form_all;
    }
    if let Some((&(last, _), rest)) = young.split_last() {
        let n = young.len() as i32;
        let mut left = young_all;
        for &(id, _) in rest {
            let take = (young_all / n).min(left);
            add_shirts(&mut rows, id, take);
            left -= take;
        }
        add_shirts(&mut rows, last, left);
        given += young_all;
    }
    if 0 < goal_count {
        let mut left = scorers_all;
        for k in 0..goal_count - 1 {
            let take = (scorers_all / goal_count).min(left);
            add_shirts(&mut rows, id_of(&goal_ids, k), take);
            left -= take;
        }
        add_shirts(&mut rows, id_of(&goal_ids, goal_count - 1), left);
        given += scorers_all;
    }
    let lots = shirts - given;
    for _ in 0..lots {
        let k = random.below(squad.len() as u32) as usize;
        add_shirts(&mut rows, squad.get(k).copied().unwrap_or(0), 1);
    }
    records.trikots.get_mut(slot)?.rows_mut().copy_from_slice(&rows);
    Some(lots.max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A's human club sells its four fixed articles on the first weekday:
    /// three pairs drawn of four, then a draw of 21 for each article (day
    /// 64 lies past the opening days' draw) and one more for each
    /// surcharge left above what it sold; the pieces leave the stock for
    /// the sold count, and the takings reach club +0x30c.
    #[test]
    fn a_sales_day_sells_the_fixed_articles() {
        let dir = std::env::var("ANSTOSS3_DIR").unwrap_or_default();
        let game = std::path::Path::new(&dir);
        if dir.is_empty() || !game.join("saves/A.an3").exists() {
            eprintln!("no A among the saves; the sales day goes unchecked");
            return;
        }
        use a3_files::an3::Save;
        let exe = Exe::open(&game.join("anstoss3.exe")).unwrap();
        let tables = MerchandiseTables::load(&exe).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (country, number) = (0..records.teams.len())
            .map(|i| &records.teams[i])
            .find(|t| (1..=4).contains(&t.human()))
            .map(|t| (u16::from(t.country()), u16::from(t.number())))
            .unwrap();
        let team = records.team(country, number).unwrap();
        let before = Range::of(&records, team).unwrap();
        let taken_before = team.get::<i32>(MERCHANDISE_TAKEN);
        let mut random = crate::random::Random::new(7);
        crate::random::record(true);
        let sold = sales_day_fixed(&mut records, &tables, country, number, 1, &mut random).unwrap();
        let draws = crate::random::recorded();
        crate::random::record(false);
        let after = Range::of(&records, records.team(country, number).unwrap()).unwrap();
        let ranges: Vec<u32> = draws.iter().map(|d| d.range).collect();
        assert_eq!(&ranges[..6], &[4; 6]);
        assert_eq!(ranges.iter().filter(|&&r| r == 0x15).count(), 4);
        let mut taken = 0i32;
        for place in 0..FIXED {
            let (b, a) = (before.article(place).unwrap(), after.article(place).unwrap());
            assert!(0 <= a.stock);
            assert_eq!(b.stock - a.stock, a.sold - b.sold);
            taken += a.taken - b.taken;
        }
        assert_eq!(sold.shirts, after.article(0).unwrap().sold - before.article(0).unwrap().sold);
        let team = records.team(country, number).unwrap();
        assert_eq!(team.get::<i32>(MERCHANDISE_TAKEN), taken_before + taken);
    }

    /// A's merchandise week leaves every article's sales as they were for
    /// the turn; its end then moves the nine weeks one on, last week's
    /// behind them, and starts the week with nothing sold or taken.
    #[test]
    fn the_sales_move_on_at_the_weeks_end_not_in_its_block() {
        let dir = std::env::var("ANSTOSS3_DIR").unwrap_or_default();
        let game = std::path::Path::new(&dir);
        if dir.is_empty() || !game.join("saves/A.an3").exists() {
            eprintln!("no A among the saves; the week's sales go unchecked");
            return;
        }
        use a3_files::an3::Save;
        let exe = Exe::open(&game.join("anstoss3.exe")).unwrap();
        let tables = MerchandiseTables::load(&exe).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (country, number) = (0..records.teams.len())
            .map(|i| &records.teams[i])
            .find(|t| (1..=4).contains(&t.human()))
            .map(|t| (u16::from(t.country()), u16::from(t.number())))
            .unwrap();
        let range = |records: &Records| Range::of(records, records.team(country, number).unwrap()).unwrap();
        let sales = |r: &Range, place: usize| -> Vec<i32> {
            (0..12).map(|k| r.i32_(place * ARTICLE + SOLD + 4 * k)).collect()
        };
        let before = range(&records);
        let places: Vec<usize> = (0..ARTICLES).filter(|&p| before.0[p * ARTICLE + ACTIVE] != 0).collect();
        assert!(places.iter().any(|&p| before.i32_(p * ARTICLE + SOLD) != 0), "A sold nothing last week");
        week(&mut records, &tables, (country, number), &mut crate::random::Random::new(7));
        let turn = range(&records);
        for &p in &places {
            assert_eq!(sales(&turn, p), sales(&before, p), "place {p} in the turn");
        }
        week_end(&mut records, (country, number));
        let after = range(&records);
        for &p in &places {
            let (b, a) = (sales(&turn, p), sales(&after, p));
            // +0x20 sold, +0x24 to +0x44 the nine weeks, +0x48 last
            // week's, +0x4c taken.
            assert_eq!(&a[1..10], &b[2..11], "place {p}");
            assert_eq!((a[0], a[10], a[11]), (0, b[0], 0), "place {p}");
        }
    }

    /// A's human club sells its other articles on the fourth weekday of
    /// day 64: a draw of 21 for each set article past the fixed four and
    /// one of 100 for its drift while it has stock or sales; the pieces
    /// leave the stock for the sold count, the popularity stays within
    /// 0 and 50, and the takings reach club +0x30c.
    #[test]
    fn a_sales_day_sells_the_other_articles() {
        let dir = std::env::var("ANSTOSS3_DIR").unwrap_or_default();
        let game = std::path::Path::new(&dir);
        if dir.is_empty() || !game.join("saves/A.an3").exists() {
            eprintln!("no A among the saves; the other articles go unchecked");
            return;
        }
        use a3_files::an3::Save;
        let exe = Exe::open(&game.join("anstoss3.exe")).unwrap();
        let tables = MerchandiseTables::load(&exe).unwrap();
        let league = crate::league::LeagueTables::load(&exe).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let team = (0..records.teams.len()).map(|i| &records.teams[i]).find(|t| (1..=4).contains(&t.human())).unwrap();
        let (country, number) = (u16::from(team.country()), u16::from(team.number()));
        let mut random = crate::random::Random::new(7);
        let fixed = sales_day_fixed(&mut records, &tables, country, number, 4, &mut random).unwrap();
        let team = records.team(country, number).unwrap();
        let before = Range::of(&records, team).unwrap();
        let taken_before = team.get::<i32>(MERCHANDISE_TAKEN);
        crate::random::record(true);
        let taken = sales_day_others(&mut records, &tables, &league, country, number, fixed, 4, &mut random).unwrap();
        let draws = crate::random::recorded();
        crate::random::record(false);
        let after = Range::of(&records, records.team(country, number).unwrap()).unwrap();
        let set = (FIXED..ARTICLES).filter(|&p| before.0[p * ARTICLE + ACTIVE] != 0).count();
        assert!(0 < set);
        assert_eq!(draws.iter().filter(|d| d.range == 0x15).count(), set);
        let mut sum = 0i32;
        for place in FIXED..ARTICLES {
            let (Some(b), Some(a)) = (before.article(place), after.article(place)) else { continue };
            assert!(0 <= a.stock);
            assert_eq!(b.stock - a.stock, a.sold - b.sold);
            assert!((0..=0x32).contains(&after.popularity(place)));
            sum += a.taken - b.taken;
        }
        assert_eq!(sum, taken);
        let team = records.team(country, number).unwrap();
        assert_eq!(team.get::<i32>(MERCHANDISE_TAKEN), taken_before.wrapping_add(taken));
    }

    /// A's human club shares the shirts its first sales day sold over
    /// its names: what the five groups leave goes by lot, one draw of the
    /// squad's size a shirt, and the names' table grows by the shirts.
    #[test]
    fn a_sales_day_shares_the_shirts_over_the_names() {
        let dir = std::env::var("ANSTOSS3_DIR").unwrap_or_default();
        let game = std::path::Path::new(&dir);
        if dir.is_empty() || !game.join("saves/A.an3").exists() {
            eprintln!("no A among the saves; the shirts' sharing goes unchecked");
            return;
        }
        use a3_files::an3::Save;
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let team = (0..records.teams.len()).map(|i| &records.teams[i]).find(|t| (1..=4).contains(&t.human())).unwrap();
        let (country, number) = (u16::from(team.country()), u16::from(team.number()));
        let slot = usize::from(team.human()) - 1;
        let squad = team.players().len() as u32;
        // Read back through the save, which a sales day's shirts must
        // reach.
        let total = |records: &Records| -> i64 {
            let saved = Records::from_save(records.to_save()).unwrap();
            saved.trikots[slot].shirts().iter().map(|&(_, n)| i64::from(n)).sum()
        };
        let before = total(&records);
        let shirts = 103;
        let mut random = crate::random::Random::new(7);
        crate::random::record(true);
        let lots = share_shirts(&mut records, country, number, shirts, &mut random).unwrap();
        let draws = crate::random::recorded();
        crate::random::record(false);
        assert_eq!(draws.len() as i32, lots);
        assert!(draws.iter().all(|d| d.range == squad));
        // with every group manned only the hundredths' cents go by lot
        assert!((0..=shirts).contains(&lots));
        let after = total(&records);
        assert!(before < after && after <= before + i64::from(shirts) + i64::from(lots));
    }

    /// A's next day, 64, is a first weekday: its human club's sales day runs the
    /// fixed articles, the shirts' sharing and the other articles one
    /// after the other on the same dice, as the three parts do alone; on
    /// a weekday other than 1 and 4 it draws nothing and sells nothing.
    #[test]
    fn a_sales_day_runs_its_three_parts_in_order() {
        let dir = std::env::var("ANSTOSS3_DIR").unwrap_or_default();
        let game = std::path::Path::new(&dir);
        if dir.is_empty() || !game.join("saves/A.an3").exists() {
            eprintln!("no A among the saves; the sales day's order goes unchecked");
            return;
        }
        use a3_files::an3::Save;
        let exe = Exe::open(&game.join("anstoss3.exe")).unwrap();
        let tables = MerchandiseTables::load(&exe).unwrap();
        let league = crate::league::LeagueTables::load(&exe).unwrap();
        let load = || Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut records = load();
        let team = (0..records.teams.len()).map(|i| &records.teams[i]).find(|t| (1..=4).contains(&t.human())).unwrap();
        let club = (u16::from(team.country()), u16::from(team.number()));
        let taken_before = team.get::<i32>(MERCHANDISE_TAKEN);
        let mut random = crate::random::Random::new(11);
        crate::random::record(true);
        sales_day(&mut records, &tables, &league, club, 1, &mut random);
        let whole: Vec<u32> = crate::random::recorded().iter().map(|d| d.range).collect();
        crate::random::record(false);
        let mut parts = load();
        let mut by_parts = crate::random::Random::new(11);
        crate::random::record(true);
        let fixed = sales_day_fixed(&mut parts, &tables, club.0, club.1, 1, &mut by_parts).unwrap();
        share_shirts(&mut parts, club.0, club.1, fixed.shirts, &mut by_parts).unwrap();
        sales_day_others(&mut parts, &tables, &league, club.0, club.1, fixed, 1, &mut by_parts).unwrap();
        let split: Vec<u32> = crate::random::recorded().iter().map(|d| d.range).collect();
        crate::random::record(false);
        assert_eq!(&whole[..6], &[4; 6]);
        assert_eq!(whole, split);
        let taken = |r: &Records| r.team(club.0, club.1).unwrap().get::<i32>(MERCHANDISE_TAKEN);
        assert_eq!(taken(&records), taken(&parts));
        assert_ne!(taken(&records), taken_before);
        let mut idle = load();
        crate::random::record(true);
        sales_day(&mut idle, &tables, &league, club, 2, &mut crate::random::Random::new(11));
        assert!(crate::random::recorded().is_empty());
        crate::random::record(false);
        assert_eq!(taken(&idle), taken_before);
    }

    #[test]
    fn prices_step_by_their_units() {
        let steps = price_steps(8000);
        assert_eq!(steps.first(), Some(&(4000, -50)));
        assert_eq!(steps.last(), Some(&(12000, 50)));
        assert!(steps.contains(&(8000, 0)));
        // Below ten euros the price goes by 50 cents, so markups share.
        let pens = price_steps(500);
        assert_eq!(&pens[..3], &[(250, -50), (300, -40), (350, -30)]);
    }

    #[test]
    fn the_chart_scales_to_a_step_above_the_best() {
        assert_eq!(chart_scale(92), 100);
        assert_eq!(chart_scale(45), 50);
        assert_eq!(chart_scale(20), 20);
        assert_eq!(chart_scale(270), 500);
    }

    #[test]
    fn rebates_follow_the_order_size() {
        let r: Vec<i32> = ORDER_SIZES.iter().map(|&n| rebate(n)).collect();
        assert_eq!(r, [-20, -10, -10, 0, 10, 10, 10, 20, 20, 20, 30]);
    }

    #[test]
    fn prices_are_cut_to_their_units() {
        let tables = MerchandiseTables {
            kinds: vec![Kind { sold_at: 8000, ..Kind::default() }, Kind { sold_at: 999, ..Kind::default() }],
            standing: [0; 4],
        };
        let mut range = Range(vec![0; 0xd34]);
        range.set_fans_discount(10);
        let shirt = Article {
            place: 0, kind: 0, markup: 0, stock: 0, ordered: 0, sold: 0, taken: 0, excluded: false,
        };
        assert_eq!(range.price(&tables, &shirt), 7200);
        let pen = Article { kind: 1, markup: 5, ..shirt };
        // 999 · 1.05 · 0.9 = 944.055 → 900 cents.
        assert_eq!(range.price(&tables, &pen), 900);
    }

    /// The named man of a proposed kind stands in the range as the game's
    /// Windows-1252 bytes, and the article's name reads him back whole.
    #[test]
    fn a_named_mans_article_keeps_his_accents() {
        let mut range = Range(vec![0; 0xd34]);
        range.put_text(OTHER_NAME, "András Schäfer");
        let at = OTHER_NAME.0;
        assert_eq!(&range.0[at..at + 15], b"Andr\xe1s Sch\xe4fer\0");
        range.put_i16(OTHER_SET, 1);
        assert_eq!(range.name("%5-T-Shirt", "", "", 2000), "András Schäfer-T-Shirt");
        range.put_text(OTHER_NAME, &"x".repeat(40));
        assert_eq!(range.text(OTHER_NAME).len(), OTHER_NAME.1 - 1, "cut to the field, nought-ended");
    }
}
