//! The talk over a transfer's fee (`FUN_00768638` asm 0x7694cc–0x769b4b):
//! once the bidders' rounds left a bidder whose contract the player took,
//! his club and that bidder bargain the fee — the seller asking, the
//! bidder offering, in thousands, round after round until the asking
//! comes down to the offer on the fee slider's steps, or one of them runs
//! out of patience. A human seller answers in dialog 308
//! (`CVerhandlungUeberAbloese`); a computer seller brings his asking down
//! by `FUN_0076e018`; a computer bidder raises its offer by
//! `FUN_0076e379`.

use crate::records::{Player, Records, Team};
use crate::transfers::Side;

/// The fee slider's steps, in thousands (`DAT_0088cb50`, `FUN_005c690b`,
/// `FUN_005c69c9`).
pub const FEE_STEPS: [(i64, i64); 8] = [
    (50, 1),
    (100, 2),
    (500, 5),
    (1000, 10),
    (5000, 50),
    (10000, 100),
    (50000, 500),
    (crate::finances::ON, 1000),
];

/// An amount's place on the fee slider, rounded down.
pub fn step(v: i32) -> i32 {
    crate::finances::step_of(&FEE_STEPS, i64::from(v))
}

/// The amount at a place of the fee slider.
pub fn amount(p: i32) -> i32 {
    crate::finances::amount_at(&FEE_STEPS, p) as i32
}

/// Whether the asking comes down to the offer (`FUN_0076f98f`): on the
/// slider's steps, no higher.
pub fn agrees(asking: i32, offer: i32) -> bool {
    step(asking) <= step(offer)
}

/// The fee's unit (`DAT_00a3b294`) and the release fee's (`DAT_00a3b3bc`).
const UNIT: i64 = 1000;
const RELEASE_UNIT: i64 = 10_000;
/// The value's cap (`DAT_00a3b29c`), the value above which the asking
/// stands at that cap (`DAT_00a3b2b0`), the asking for a man of no value
/// (`DAT_00a3b330`).
const MOST_VALUE: i64 = 250_000_000;
const HIGH_VALUE: i64 = 50_000_000;
const NO_VALUE_ASKING: i64 = 1_000_000;
/// The asking: five times the value.
const ASKING_TIMES: i64 = 5;
/// The money figure's bounds (`DAT_00a3b2e8`, `DAT_00a3b314`) and the
/// seller's depth (`DAT_00a3b308`).
const RICH: i64 = 5_000_000;
const WELL: i64 = 2_000_000;
const DEEP: i64 = 3_000_000;
/// The factors by a club's money figure, from rich to poor (0x835104,
/// 0x832010, 0x835100, 0x8350fc, 0x8311e8); the poorest seller's
/// (0x8350f8) and buyer's (0x81c088).
const BY_MONEY: [f32; 5] = [1.4, 1.2, 1.05, 0.95, 0.9];
const POOREST_SELLER: f32 = 0.85;
const POOREST_BUYER: f32 = 0.8;
/// More for a man the pick values above 120 (0x8350f4), and for a hard
/// seller; the factor beyond which a seller is hard (0x833ff8).
const WANTED_MORE: f32 = 0.1;
const HARD_FROM: f64 = 1.3;
/// A hard seller's flags (+0x2fa): hard, and pressing.
const HARD: u16 = 3;
const PRESSING: u16 = 1;
/// The bidder's start by the seller's money: deep in debt, in debt, else
/// (0x3f733333, 0x3f866666, 0x3f8ccccd).
const BIDDER_DEEP: f32 = 0.95;
const BIDDER_DEBT: f32 = 1.05;
const BIDDER_START: f32 = 1.1;
/// More for a position the buyer lacks (0x8328d4); less for each man of a
/// squad beyond 18 (0x8328d8), from a marked country (0x8328dc), out a
/// week or five (0x8350f0, 0x8350ec), with an injury of over a hundred
/// days (0x81564c), banned (0x833d94); never under a fifth (0x833f30).
const LACKS: f32 = 0.2;
const SQUAD_EASE: i32 = 0x12;
const PER_MAN: f32 = 0.02;
const MARKED: f32 = 0.4;
const OUT_WEEK: f32 = 0.05;
const OUT_LONG: f32 = 0.15;
const LONG_INJURY: f32 = 0.3;
const LONG_INJURY_DAYS: u8 = 100;
const BANNED: f32 = 0.6;
const LEAST_FACTOR: f32 = 0.2;
/// The bidder's most over the value: for a man listed for a fee
/// (0x82e5c0), else (0x832010).
const MOST_LISTED: f32 = 1.1;
const MOST_OTHER: f32 = 1.2;
/// The opening offers, in hundredths of the bounds: the seller 120 and a
/// draw in 21 above his least, the bidder 80 less such a draw below its
/// most, each with its manager's skill.
const SELLER_OPENS: i64 = 120;
const BIDDER_OPENS: i64 = 80;
const OPENING_DRAW: u32 = 21;
/// Each side's patience (+0x40) as the rounds start.
const PATIENCE: i16 = 9;
/// `FUN_0076e379`'s raise: under 40 in a hundred 5 per cent (0x80e740),
/// else 1 to 10 per cent; the patience a cut-down offer brings back.
const RAISE_ODDS: u32 = 40;
const RAISE: f64 = 1.05;
const MET_PATIENCE: i16 = 6;
/// `FUN_0076e018`'s cuts of the asking: three per cent (0x835108) when
/// the offer has barely come up, five (0x833f80) in forty; eight to
/// twelve and one to eleven per cent with a draw (92 and 99 less one),
/// and ten (0x833fa0) in forty between a tenth of the way and its odds.
const OFF_LITTLE: f64 = 0.97;
const OFF_SOME: f64 = 0.95;
const OFF_FAR: f64 = 0.90;

/// A running fee talk (`0x1c5bf38`): the seller's frame and the bidder's
/// whose contract the player took (+0x2b4), their asking and offer (+0x54
/// each, in thousands), their patience (+0x40) and whether they are out
/// (+0x02), and the bounds `FUN_0076d60e` set.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FeeTalk {
    pub player: u16,
    pub seller: Side,
    pub buyer: Side,
    /// Each side's human manager, 0 for the computer (frame +0x00).
    pub managers: [u8; 2],
    /// What the man is worth to the talk, in the game's money (-0x34).
    pub value: i64,
    /// The first asking (+0x30c), what the buyer can pay of it (+0x308),
    /// the least the seller takes (+0x2fc), the most the bidder pays
    /// (+0x300), in thousands.
    pub asking: i32,
    pub affordable: i32,
    pub least: i32,
    pub most: i32,
    /// The last offer the seller has seen (+0x304), in thousands; the
    /// block is zeroed when the talk ends, so it starts at nothing.
    pub seen: i32,
    /// A hard seller's flags (+0x2fa); the release fee as a cap (+0x310,
    /// +0x314, in the game's money).
    pub hard: u16,
    pub fixed: Option<i64>,
    /// The seller's asking and the bidder's offer (frames' +0x54).
    pub demand: i32,
    pub offer: i32,
    pub patience: [i16; 2],
    pub out: [bool; 2],
    /// Whether he would come at once: the bidder's terms "ab sofort"
    /// (+0x3a 0x20), which the dialog's header tells.
    pub at_once: bool,
    /// The rounds gone (+0x324, `DAT_01c5c25c`).
    pub round: i16,
}

/// How a fee talk ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    /// Agreed on the fee, in the game's money.
    Agreed(i64),
    /// One side broke the talk off.
    Failed,
}

impl FeeTalk {
    /// The man is worth to the talk (`FUN_00709e0b` for a man listed for
    /// a fee: a month's worth for each month his contract runs, nine at
    /// most; else `FUN_00709cba`: his market value by the hundredth, times
    /// 100 — 120 when the seller has no other man at his position, 10
    /// more with one (not a keeper's or a forward's place 3 or 10), two
    /// more for each man his squad lacks of 20); 250 Mio at most.
    fn value(records: &Records, values: &crate::value::ValueTables, p: &Player, seller: &Team, listed: bool) -> i64 {
        let position = p.positions()[0];
        let star = records.globals.stars().get(usize::from(position)) == Some(&p.id());
        let worth = crate::value::Worth {
            strength: p.strength(),
            position,
            talent: p.talent(),
            age: crate::free_agents::age(records, p),
            good: p.good(),
            character: p.traits(),
            qualities: p.qualities(),
            star,
            kind_12_matches: p.kind_12_matches(),
        };
        let years = i32::from(p.contract() & 0xfff) - i32::from(records.globals.start_year());
        let month = u32::from(records.globals.date()[1]);
        if listed {
            let months = values.months_left(years, month);
            if months < 1 {
                return 0;
            }
            return (values.monthly(&worth) * i64::from(months.min(9))).min(MOST_VALUE);
        }
        let mut same = 0;
        for id in seller.players() {
            if id != p.id() && records.player(id).is_some_and(|q| q.positions()[0] == position) {
                same += 1;
            }
        }
        let mut weight: i64 = if same == 0 { 120 } else { 100 };
        if same == 1 && position != 3 && position != 10 {
            weight += 10;
        }
        let squad = i64::from(seller.player_count() as i16);
        if squad < 20 {
            weight += (20 - squad) * 2;
        }
        (values.market_value(&worth, years, month) / 100 * weight).min(MOST_VALUE)
    }

    /// `FUN_0076d60e`: the talk's bounds and the opening asking and offer.
    /// The asking is five times the value (250 Mio at a value over 50 Mio,
    /// 1 Mio at none), at least the release fee; the seller's least is the
    /// value times his factor — by his money, more for a man the pick
    /// values above 120, and for one he holds hard (over 1.3, not listed
    /// for a fee and no release fee) — for a man listed for a fee the
    /// value itself unless the factor lies under 1; the bidder's most the
    /// value times its own factor (`bargain` below) and 1.1 (listed) or
    /// 1.2, the release fee at most. A human seller opens on the asking;
    /// a computer one at 120 and a draw in 21 and his manager's skill
    /// hundredths of his least (with a release fee the asking, twice the
    /// least at most); a computer bidder at 80 less a draw in 21 and its
    /// manager's skill hundredths of its most, a human one at nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        records: &Records,
        random: &mut crate::random::Random,
        tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
        medical: &crate::medical::MedicalTables,
        player: u16,
        seller: Side,
        buyer: Side,
        managers: [u8; 2],
    ) -> Option<Self> {
        let p = records.player(player)?;
        let seller_team = records.team(u16::from(seller.0), seller.1 as u16)?;
        let buyer_team = records.team(u16::from(buyer.0), buyer.1 as u16)?;
        let listed = crate::transfers::listed_terms(records, player) == Some(crate::transfers::FOR_A_FEE);
        let fixed = (p.fixed_fee() > 0).then(|| i64::from(p.fixed_fee()) * RELEASE_UNIT);
        let value = Self::value(records, tables.1, p, seller_team, listed);
        let mut asking = if value > HIGH_VALUE {
            MOST_VALUE / UNIT
        } else if value > 0 {
            value * ASKING_TIMES / UNIT
        } else {
            NO_VALUE_ASKING / UNIT
        };
        if let Some(fee) = fixed
            && fee > asking * UNIT
        {
            asking = fee / UNIT;
        }
        let prices = records.globals.fund_prices();
        let agreed = records.agreed();
        // FUN_00622bd9; DAT_00a3b298's cap on it lies beyond any asking.
        let investable = crate::finances::Balance::of(buyer_team, prices, &agreed).investable() / UNIT;
        let affordable = asking.min(investable);
        let by_money = |money: i64, poorest: f32| -> f32 {
            if money > RICH {
                BY_MONEY[0]
            } else if money > WELL {
                BY_MONEY[1]
            } else if money > 0 {
                BY_MONEY[2]
            } else if money > -WELL {
                BY_MONEY[3]
            } else if money > -RICH {
                BY_MONEY[4]
            } else {
                poorest
            }
        };
        let times = |f: f32, by: f32| (f64::from(f) * f64::from(by)) as f32;
        let plus = |f: f32, by: f32| (f64::from(f) + f64::from(by)) as f32;
        let seller_money = crate::finances::figure(seller_team, prices);
        let wanted = crate::transfers::wanted(tables.1, p);
        let mut f = times(1.0, by_money(seller_money, POOREST_SELLER));
        if wanted {
            f = plus(f, WANTED_MORE);
        }
        let mut hard = 0;
        if f64::from(f) > HARD_FROM && !listed && fixed.is_none() {
            hard = HARD;
            f = plus(f, WANTED_MORE);
        }
        let seller_skill = crate::settlement::manager_skill(records, seller_team);
        let mut least = if listed && f >= 1.0 {
            value / UNIT
        } else {
            (value as f64 * f64::from(f)) as i64 / UNIT
        };
        if let Some(fee) = fixed
            && least * UNIT > fee
        {
            least = fee / UNIT;
        }
        let demand = if managers[0] != 0 {
            asking
        } else if fixed.is_some() {
            asking.min(2 * least)
        } else {
            let share = i64::from(random.below(OPENING_DRAW)) + SELLER_OPENS + seller_skill;
            (share as f64 * f64::from(least as f32) / 100.0) as i64
        };
        // The bidder's factor.
        let mut g = if seller_money < -DEEP {
            BIDDER_DEEP
        } else if seller_money < 0 {
            BIDDER_DEBT
        } else {
            BIDDER_START
        };
        if wanted {
            g = plus(g, WANTED_MORE);
        }
        let position = p.positions()[0];
        let lacks = !buyer_team
            .players()
            .into_iter()
            .any(|id| records.player(id).is_some_and(|q| q.positions()[0] == position));
        if lacks {
            g = plus(g, LACKS);
        }
        let squad = i32::from(buyer_team.player_count() as i16);
        if squad > SQUAD_EASE {
            g = (f64::from(g) - f64::from(squad - SQUAD_EASE) * f64::from(PER_MAN)) as f32;
        }
        g = times(g, by_money(crate::finances::figure(buyer_team, prices), POOREST_BUYER));
        if tables.0.marked_country(seller_team.country()) {
            g = plus(g, -MARKED);
        }
        let out = crate::load::days_to(&records.globals, p.injured_to());
        if out >= 7 {
            g = plus(g, -OUT_WEEK);
        }
        if out > 0x23 {
            g = plus(g, -OUT_LONG);
        }
        // 0x76ddb2: the injury's kind alone (+0x2e), healed or not — a man
        // keeps the kind of his last injury after its days ran out.
        if p.injury_kind() != 0 && medical.base_days(p.injury_kind()) > LONG_INJURY_DAYS {
            g = plus(g, -LONG_INJURY);
        }
        if crate::load::days_to(&records.globals, p.long_to()) != 0 {
            g = plus(g, -BANNED);
        }
        if f64::from(g) <= 0.2 {
            g = LEAST_FACTOR;
        }
        let buyer_skill = crate::settlement::manager_skill(records, buyer_team);
        let over = if listed { MOST_LISTED } else { MOST_OTHER };
        let mut most = (value as f64 * f64::from(g) * f64::from(over)) as i64 / UNIT;
        let mut offer = if managers[1] != 0 {
            0
        } else {
            let share = BIDDER_OPENS - i64::from(random.below(OPENING_DRAW)) + buyer_skill;
            (share as f64 * f64::from(most as f32) / 100.0) as i64
        };
        if let Some(fee) = fixed {
            if most * UNIT > fee {
                most = fee / UNIT;
            }
            offer = offer.min(most);
        }
        Some(Self {
            player,
            seller,
            buyer,
            managers,
            value,
            asking: asking as i32,
            affordable: affordable as i32,
            least: least as i32,
            most: most as i32,
            hard,
            fixed,
            demand: demand as i32,
            offer: offer as i32,
            seen: 0,
            patience: [PATIENCE; 2],
            out: [false; 2],
            at_once: false,
            round: 0,
        })
    }

    /// After the seller's turn: out, the talk fails; his asking down to
    /// the offer, agreed on the offer.
    pub fn after_seller(&mut self) -> Option<Ending> {
        if self.out[0] {
            return Some(Ending::Failed);
        }
        if agrees(self.demand, self.offer) {
            self.demand = self.offer;
            return Some(self.agreed());
        }
        None
    }

    /// The computer seller's turn (`FUN_0076e018`): holding out hard and
    /// not pressing, an offer under his least costs him three patience
    /// and brings the pressing bit on; pressing, an offer at or under it
    /// costs one and out of patience he is out, else the bit goes off. An
    /// offer not over the last he saw costs two patience. Else, the
    /// offer risen, his asking comes down by how far the offer reached
    /// towards it, and one patience less; never under his least, under
    /// the offer, or over the release fee's cap.
    pub fn computer_seller_turn(&mut self, random: &mut crate::random::Random) {
        let mut roll = -1;
        if self.hard != 0 {
            if self.hard & PRESSING == 0 {
                if self.offer < self.least {
                    self.patience[0] -= 3;
                    if self.patience[0] < 1 {
                        self.out[0] = true;
                    }
                    self.hard |= PRESSING;
                    return;
                }
            } else if self.offer <= self.least {
                self.patience[0] -= 1;
                if self.patience[0] > 0 {
                    return;
                }
                self.out[0] = true;
                return;
            } else {
                self.hard &= !PRESSING;
                roll = 0;
            }
        }
        if self.seen >= self.offer {
            self.patience[0] -= 2;
            if self.patience[0] < 1 {
                self.out[0] = true;
            }
            return;
        }
        // How far the offer came up towards the asking, in hundredths.
        let mut pct = 5.0f32;
        let gap = self.demand - self.seen;
        if gap > 0 {
            pct = ((self.offer - self.seen) as f32 * 100.0) / gap as f32;
        }
        self.seen = self.offer;
        if roll == -1 {
            roll = random.below(100) as i32;
        }
        if pct <= 5.0 {
            self.demand = (f64::from(self.demand) * OFF_LITTLE) as i32;
        } else if roll < 40 {
            self.demand = (f64::from(self.demand) * OFF_SOME) as i32;
        } else if pct <= 10.0 {
            let by = f64::from(92 - random.below(5) as i32);
            self.demand = (by * f64::from(self.demand as f32) / 100.0) as i32;
        } else if roll < 40 {
            self.demand = (f64::from(self.demand) * OFF_FAR) as i32;
        } else {
            let by = f64::from(99 - random.below(10) as i32);
            self.demand = (by * f64::from(self.demand as f32) / 100.0) as i32;
        }
        if self.demand < self.least {
            self.demand = self.least;
        }
        if self.demand < self.offer {
            self.demand = self.offer;
        }
        if let Some(cap) = self.fixed
            && (cap as u32) < self.demand as u32
        {
            self.demand = cap as i32;
        }
        self.patience[0] -= 1;
        if self.patience[0] < 1 {
            self.out[0] = true;
        }
    }

    /// The bidder's turn (a computer's by `FUN_0076e379`) and the round's
    /// end: out, the talk fails; the asking down to the offer, agreed on
    /// the asking. (A human bidder stays in on his opening terms
    /// (`FUN_0076a19b`) and never takes the man: the winner's of a
    /// talk's rounds is a computer club's frame.)
    pub fn bidder_turn(&mut self, random: &mut crate::random::Random) -> Option<Ending> {
        if self.managers[1] == 0 {
            self.raise(random);
        }
        if self.out[1] {
            return Some(Ending::Failed);
        }
        if agrees(self.demand, self.offer) {
            self.offer = self.demand;
            return Some(self.agreed());
        }
        self.round += 1;
        None
    }

    fn agreed(&self) -> Ending {
        Ending::Agreed(i64::from(self.demand) * UNIT)
    }

    /// `FUN_0076e379`: two less patience for an offer already at the most
    /// and two for one under half the asking; then under 40 in a hundred
    /// the offer 5 per cent up, else 1 to 10 per cent and a draw in two
    /// less patience; one less again. Beyond the most it stands at the
    /// most (in the first three rounds his patience at 1); else beyond
    /// nine tenths of it one less in the first three rounds, and in the
    /// first four at least 1. Beyond the asking it meets it, his patience
    /// at 6. Run out, he is out.
    fn raise(&mut self, random: &mut crate::random::Random) {
        let patience = &mut self.patience[1];
        if self.offer == self.most {
            *patience -= 2;
        }
        if self.offer < self.demand / 2 {
            *patience -= 2;
        }
        if random.below(100) < RAISE_ODDS {
            self.offer = (f64::from(self.offer) * RAISE) as i32;
        } else {
            let by = f64::from(random.below(10) + 101);
            self.offer = (by * f64::from(self.offer as f32) / 100.0) as i32;
            *patience -= random.below(2) as i16;
        }
        *patience -= 1;
        if self.offer as u32 > self.most as u32 {
            self.offer = self.most;
            if self.round < 3 {
                *patience = 1;
            }
        } else if self.offer as u32 > self.most as u32 / 10 * 9 {
            if self.round < 3 {
                *patience -= 1;
            }
            if self.round < 4 && *patience < 1 {
                *patience = 1;
            }
        }
        if self.offer > self.demand {
            self.offer = self.demand;
            *patience = MET_PATIENCE;
        }
        if *patience < 1 {
            self.out[1] = true;
        }
    }

    /// The seller's answer in dialog 308: his asking at a slider's step
    /// (`FUN_005bce4d`), at the top step beyond the first asking holding
    /// out (+0x2fa bit 0, `FUN_005bcdc3`).
    pub fn ask(&mut self, demand: i32, pressing: bool) {
        self.demand = demand;
        if pressing {
            self.hard |= PRESSING;
        } else {
            self.hard &= !PRESSING;
        }
    }

    /// Whether the seller's slider stands at its top step, past the first
    /// asking (+0x2fa bit 0).
    pub fn pressing(&self) -> bool {
        self.hard & PRESSING != 0
    }
}

/// What the failed fee talk leaves the seller to make up for (`FUN_00769e12`'s
/// parameters, held in `Season::salary_raise` while dialog 4 runs): the
/// man, the seller's club, the club the fee was refused at, the club of
/// the talk's winning bid frame (`c1ec`'s frame, while any bid won it),
/// the best offer in thousands, the seller's mood weight and patience
/// from the talk, the man's own contract terms and the winning frame's
/// terms as shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Raise {
    pub player: u16,
    pub seller: Side,
    pub bidder: Side,
    pub winner: Option<Side>,
    pub fee: i32,
    pub mood: i16,
    pub patience: i16,
    pub terms: [u8; crate::transfers::TERMS],
    pub offered: [u8; crate::transfers::TERMS],
}

/// A failed talk's silent compensation at a computer seller
/// (`FUN_00769e12`): weigh the best offer against what the man's own
/// terms are worth at the winning bid's club, his mood in the talk
/// lifting the worth; where the offer exceeds that by more than forty
/// per cent,
/// the seller signs him a fresh contract at his own club, its salary and
/// bonuses raised by half the ratio again (between one and two times),
/// the salary rounded down to fifties once over a thousand. Only these
/// three words go back to the man; the fee and the contract run on.
/// Whether it raised.
///
/// The original weighs the raw contract block at the winner (its byte 12
/// the contract's low byte), the replica its normalised terms (byte 12
/// the years); the difference reaches the ratio only for men whose fee
/// words matter there, and the replica keeps one layout.
pub fn computer_raise(
    records: &mut Records,
    tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
    random: &mut crate::random::Random,
    raise: &Raise,
) -> bool {
    // The winning frame's club, `c1ec`'s frame; while no bid has won the
    // talk the original weighs at whatever its index leaves in the block
    // — with no winner its offer word is the stand-in one, which never
    // clears the ratio anyway.
    let Some(winner) = raise.winner else {
        return false;
    };
    let (winner, seller) = (
        records.team(u16::from(winner.0), winner.1 as u16),
        records.team(u16::from(raise.seller.0), raise.seller.1 as u16),
    );
    let (Some(player), Some(winner), Some(seller)) = (records.player(raise.player), winner, seller) else {
        return false;
    };
    let Some(worth) = crate::transfers::offer_worth(records, tables, player, winner, &raise.terms) else {
        return false;
    };
    let divisor = worth + i32::from(raise.mood);
    // Single precision, as the original divides.
    let ratio = if divisor == 0 { 1.0 } else { raise.fee as f32 / divisor as f32 };
    if ratio <= 1.4 {
        return false;
    }
    let Some(fresh) = crate::free_agents::fresh_contract(records, raise.player, seller.level(), tables, random) else {
        return false;
    };
    let factor = (ratio / 2.0 + 0.5).clamp(1.0, 2.0);
    let word = |at: usize| u16::from_le_bytes([fresh[at], fresh[at + 1]]);
    let scaled = |at: usize| crate::tickets::ftol(f64::from(word(at)) * f64::from(factor)) as u16;
    let mut salary = scaled(0);
    if salary > 1000 {
        // `FUN_0067575a`: the fifties it keeps.
        salary /= 50;
        salary *= 50;
    }
    let (appearance, goal) = (scaled(2), scaled(4));
    if let Some(p) = records.player_mut(raise.player) {
        p.set_salary(salary);
        p.set_appearance_bonus(appearance);
        p.set_goal_bonus(goal);
    }
    true
}

/// What a broken-off fee talk weighs (`FUN_0076e9c1`): the band of how
/// far the winning bid's terms beat the man's own at the seller's club,
/// and the step the fee the talk had already agreed adds to it as a
/// share of his market value. A talk that breaks off has agreed on
/// nothing, so that step stays at its nought-ratio rung of five and
/// only a band-1 talk — the bid's terms past two and a half times his
/// own — sums under seven and touches the man or either club at all;
/// every recorded break-off stays at the higher bands and shuts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Broken {
    pub raise: Raise,
    /// The band `local_32`: 1 when the bid's terms far beat his own,
    /// 6 when they barely do.
    pub band: i16,
    /// Whether band and step together stayed under seven.
    pub reacts: bool,
}

/// Read the broken-off talk (`FUN_0076e9c1`): weigh the winning bid
/// frame's terms against the man's own at the seller's own club — the
/// talk's frame nought, not the bidder's — bare and before its years are
/// averaged (`FUN_00709299`, the bid's own signing word against a plain
/// nought), and set that band against the fee the talk had already
/// agreed to as a share of his market value.
pub fn broken_off(
    records: &Records,
    tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
    talk: &crate::transfers::PurchaseTalk,
    fee: &FeeTalk,
) -> Broken {
    let winner = talk.winner.and_then(|k| if k == 0 { Some(talk.seller) } else { talk.bidders.get(k - 1).copied() });
    let raise = Raise {
        player: talk.player,
        seller: talk.seller,
        bidder: fee.buyer,
        winner,
        fee: talk.best,
        mood: talk.asking.mood,
        patience: talk.asking.patience,
        terms: crate::transfers::terms(records, talk.player),
        // `c1ec`'s frame; while no bid has won the talk the original
        // reads terms out before frame nought, the replica its asking.
        offered: talk
            .winner
            .and_then(|k| talk.frame(k))
            .or_else(|| talk.frame(0))
            .map_or([0; crate::transfers::TERMS], |f| f.terms),
    };
    let (Some(player), Some(seller)) = (
        records.player(raise.player),
        records.team(u16::from(raise.seller.0), raise.seller.1 as u16),
    ) else {
        return Broken { raise, band: 6, reacts: false };
    };
    let signing = |t: &[u8; crate::transfers::TERMS]| {
        u32::from_le_bytes([t[8], t[9], t[10], t[11]]) as i32
    };
    let offered = crate::transfers::offer_score(records, tables, player, seller, &raise.offered, signing(&raise.offered));
    let own = crate::transfers::offer_score(records, tables, player, seller, &raise.terms, 0);
    let band = terms_band(offered.unwrap_or(0), own.unwrap_or(0));
    let value = market_value(records, tables.1, player);
    // The fee the talk has agreed to against his market value, in single
    // precision as the original divides. No break-off writes that word
    // (the talk record's +0x7c, only the agreed move does — `fee.seen`
    // stays nought here), so the recorded season's and the league's
    // break-offs, at bands 4 to 6, all add five and stay shut; the one
    // dialog 4 the season recording pressed waits for a band-1 talk.
    let offer = if value == 0 { 1.0 } else { fee.seen as f32 * 1000.0 / value as f32 };
    let step = offer_step(offer);
    Broken { raise, band, reacts: band + step < 7 }
}

/// How much better the winning bid's terms are for the man than his
/// own, as the broken-off talk bands them (`FUN_0076e9c1`'s `local_32`):
/// six when they barely beat what he has, one past two and a half times
/// its worth. A man whose own terms are worth nothing lands in six.
fn terms_band(offered: i32, own: i32) -> i16 {
    if own == 0 {
        return 6;
    }
    let ratio = offered as f32 / own as f32;
    if ratio <= 1.2 {
        6
    } else if ratio <= 1.4 {
        5
    } else if ratio <= 1.7 {
        4
    } else if ratio <= 2.1 {
        3
    } else if ratio <= 2.5 {
        2
    } else {
        1
    }
}

/// The step the band takes over an offer standing at `ratio` of what it
/// must beat: generous far under it, mean far over (`FUN_0076e9c1`, the
/// same table `FUN_0043a743` uses for the dialog's patience).
fn offer_step(ratio: f32) -> i16 {
    if ratio < 0.5 {
        5
    } else if ratio < 0.8 {
        4
    } else if ratio < 1.0 {
        3
    } else if ratio < 1.05 {
        2
    } else if ratio < 1.15 {
        1
    } else if ratio <= 1.6 {
        0
    } else {
        -1
    }
}

/// The mood the broken-off talk leaves the man with once the raise has
/// been dealt with (`FUN_0076e9c1`'s `local_1c` and its switch): the bid
/// worth against what his own terms are worth at the seller's club — the
/// gate pops that club here, its other pop only feeding an unported
/// branch — his mood in the talk lifting the worth, stepping the band; the bitter
/// bands give him reasons against the club and the league, and all of
/// them sour him on the trainer. From the stepped band eight up nothing
/// moves, which is how the original leaves most broken-off talks at
/// nothing at all. Read it from the records as `computer_raise` left
/// them — the raised salary weighs.
pub fn broken_off_mood(
    records: &Records,
    tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
    raise: &Raise,
    band: i16,
) -> Option<(u32, i32)> {
    let (Some(player), Some(seller)) = (
        records.player(raise.player),
        records.team(u16::from(raise.seller.0), raise.seller.1 as u16),
    ) else {
        return None;
    };
    let worth = crate::transfers::offer_worth(records, tables, player, seller, &raise.terms).unwrap_or(0);
    let divisor = worth + i32::from(raise.mood);
    // Single precision, as the original divides.
    let ratio = if divisor < 1 { 2.0 } else { raise.fee as f32 / divisor as f32 };
    match band + offer_step(ratio) {
        0 | 1 => Some((0x4000 | 0x20, -8)),
        2 => Some((0x4000 | 0x20, -5)),
        3 => Some((0x4000 | 0x20, -3)),
        4 => Some((0x20, -5)),
        5 => Some((0x20, -3)),
        6 => Some((0, -4)),
        7 => Some((0, -2)),
        _ => None,
    }
}

/// Hand the broken-off talk's mood over to the man (`FUN_00770800` once
/// per reason, `FUN_007007a1` for the trainer).
pub fn apply_broken_off_mood(
    records: &mut Records,
    mood: &crate::mood::MoodTables,
    player: u16,
    effect: Option<(u32, i32)>,
) {
    let Some((reasons, trainer)) = effect else {
        return;
    };
    if let Some(p) = records.player_mut(player) {
        for bit in [0x4000, 0x20] {
            if reasons & bit != 0 {
                mood.set_reasons(p, bit);
            }
        }
        crate::mood::change_trainer(p, trainer);
    }
}

/// His market value (`FUN_00708836`) by his contract's years left.
pub(crate) fn market_value(records: &Records, values: &crate::value::ValueTables, p: &crate::records::Player) -> i64 {
    let years = (i32::from(p.contract() & 0xfff) - i32::from(records.globals.start_year())).max(0);
    let position = p.positions()[0];
    let worth = crate::value::Worth {
        strength: p.strength(),
        position,
        talent: p.talent(),
        age: crate::free_agents::age(records, p),
        good: p.good(),
        character: p.traits(),
        qualities: p.qualities(),
        star: records.globals.stars().get(usize::from(position)) == Some(&p.id()),
        kind_12_matches: p.kind_12_matches(),
    };
    values.market_value(&worth, years, u32::from(records.globals.date()[1]))
}

/// The patience the dialog's OK leaves the seller with (`FUN_0043a743`):
/// the best offer against what the edited terms are worth at his own
/// club — the dialog asks him to raise them there — his mood lifting the
/// worth. The lower the offer stands under that worth, the more patient
/// he is made; a hundred and sixty per cent over costs him a point. The
/// talk's patience plus the step, kept within 0 to 7.
pub fn raise_patience(
    records: &Records,
    tables: (&crate::contract::ContractTables, &crate::value::ValueTables),
    raise: &Raise,
) -> i16 {
    let (Some(player), Some(seller)) = (
        records.player(raise.player),
        records.team(u16::from(raise.seller.0), raise.seller.1 as u16),
    ) else {
        return raise.patience;
    };
    let worth = crate::transfers::offer_worth(records, tables, player, seller, &raise.terms).unwrap_or(0);
    let divisor = worth + i32::from(raise.mood);
    // Single precision, as the original divides.
    let ratio = if divisor < 1 { 2.0 } else { raise.fee as f32 / divisor as f32 };
    (raise.patience + offer_step(ratio)).clamp(0, 7)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fee_slider_rounds_to_its_steps() {
        // Nsoki's asking of 10 350 thousands stands at 10 Mio on the slider.
        assert_eq!(amount(step(10_350)), 10_000);
        assert_eq!(amount(step(2_017)), 2_000);
        assert!(agrees(2_049, 2_000) && !agrees(2_050, 2_049));
    }

    /// A talk on Nsoki's bounds (least 2 070, asking 10 000) for the
    /// seller's-turn tests.
    fn seller_at(least: i32, demand: i32, offer: i32, seen: i32, hard: u16) -> FeeTalk {
        FeeTalk {
            player: 3262,
            seller: (14, 84),
            buyer: (59, 3),
            managers: [0, 0],
            value: 2_070_000,
            asking: 10_350,
            affordable: 0,
            least,
            most: 2_459,
            seen,
            hard,
            fixed: None,
            demand,
            offer,
            patience: [9, 9],
            out: [false, false],
            at_once: false,
            round: 0,
        }
    }

    #[test]
    fn the_computer_seller_asks_less_as_the_offer_rises() {
        let mut random = crate::random::Random::from_state(1, 1);
        // The offer risen from 800 to 900 of the 9 200 between — a
        // hundredth of the way — three per cent off the asking, and the
        // seller remembers the offer; one patience less.
        let mut fee = seller_at(2_070, 10_000, 900, 800, 0);
        fee.computer_seller_turn(&mut random);
        assert_eq!((fee.seen, fee.patience[0], fee.out[0]), (900, 8, false));
        assert!((9_699..=9_700).contains(&fee.demand));
        // An offer not over the last he saw costs two patience and holds
        // the asking.
        let mut fee = seller_at(2_070, 10_000, 900, 900, 0);
        fee.computer_seller_turn(&mut random);
        assert_eq!((fee.patience[0], fee.demand), (7, 10_000));
        // Holding out hard (+0x2fa 2) and not pressing, an offer under
        // his least costs three and brings the pressing bit on.
        let mut fee = seller_at(2_070, 10_000, 900, 0, 2);
        fee.computer_seller_turn(&mut random);
        assert_eq!((fee.patience[0], fee.hard, fee.demand), (6, 3, 10_000));
        // Pressing, an offer at his least costs one patience; out of
        // patience, he is out.
        let mut fee = seller_at(900, 10_000, 900, 900, 1);
        fee.patience[0] = 1;
        fee.computer_seller_turn(&mut random);
        assert!(fee.out[0]);
    }
    /// A release fee counts in ten thousands (`DAT_00a3b3bc`): FC Nantes
    /// sold player 5696 (release fee 145) to Auxerre for 1.45 Mio on day
    /// 219 of save A's season, the release fee standing under the
    /// seller's least; a man of Nantes with that release fee has the
    /// bidder's most capped at 1 450 thousands.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and save A beside it"]
    fn a_release_fee_counts_in_ten_thousands() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR").map(std::path::PathBuf::from) else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let Ok(save) = a3_files::an3::Save::read(&dir.parent().unwrap().join("saves-kept").join("A.an3")) else {
            eprintln!("no save A among the saves");
            return;
        };
        let mut records = Records::from_save(save).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let contract = crate::contract::ContractTables::load(&exe).unwrap();
        let value = crate::value::ValueTables::load(&exe).unwrap();
        let medical = crate::medical::MedicalTables::load(&exe).unwrap();
        let (seller, buyer) = ((20, 23), (20, 14));
        let id = records.team(20, 23).unwrap().players()[0];
        records.player_mut(id).unwrap().set_fixed_fee(145);
        let mut random = crate::random::Random::from_state(1, 1);
        let fee = FeeTalk::open(&records, &mut random, (&contract, &value), &medical, id, seller, buyer, [0, 0]).unwrap();
        assert_eq!(fee.fixed, Some(1_450_000));
        assert!(fee.most <= 1_450 && fee.offer <= fee.most);
    }

    /// Day 186 of the recorded season: the computer-only talk over 3083,
    /// healed but keeping the kind of a 112-day injury, bounds the bidder's
    /// most by 0.66 (1.1 less 15 men over 18, by its money 1.2, less 0.3)
    /// over 1.2 of his value 1 108 800 — 878 thousands, as the original.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season from $ANSTOSS3_ORACLE"]
    fn a_healed_mans_old_long_injury_lowers_the_bid() {
        let (Some(dir), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no day-185 save among the saves: ANSTOSS3_DIR or ANSTOSS3_ORACLE is not set");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let Ok(save) = a3_files::an3::Save::read(&std::path::Path::new(&oracle).join("runs/season/day-185.an3")) else {
            eprintln!("no day-185 save among the saves");
            return;
        };
        let records = Records::from_save(save).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let contract = crate::contract::ContractTables::load(&exe).unwrap();
        let value = crate::value::ValueTables::load(&exe).unwrap();
        let medical = crate::medical::MedicalTables::load(&exe).unwrap();
        let player = records.player(3083).unwrap();
        assert_eq!((player.injured_to(), player.injury_kind()), ([0, 0], 37));
        let mut random = crate::random::Random::from_state(1, 1);
        let fee = FeeTalk::open(&records, &mut random, (&contract, &value), &medical, 3083, (14, 77), (14, 77), [0, 0]).unwrap();
        assert_eq!((fee.value, fee.most), (1_108_800, 878));
    }

    /// The dialog's OK (`FUN_0043a743`) weighs the best offer at the
    /// seller's own club, not at the winning bidder's: an offer exactly at
    /// what the man's terms are worth there lifts the talk's patience by
    /// two, a hundred per cent over costs him one, and a mood dragging
    /// the worth under nought stands him at the double ratio — one off.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and save A beside it"]
    fn the_dialogs_ok_weighs_the_offer_at_the_sellers_own_club() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR").map(std::path::PathBuf::from) else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let Ok(save) = a3_files::an3::Save::read(&dir.parent().unwrap().join("saves-kept").join("A.an3")) else {
            eprintln!("no A among the saves");
            return;
        };
        let records = Records::from_save(save).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let contract = crate::contract::ContractTables::load(&exe).unwrap();
        let value = crate::value::ValueTables::load(&exe).unwrap();
        let terms = crate::transfers::terms(&records, 3262);
        let worth_at = |club: (u8, i16)| {
            let (p, team) = (records.player(3262).unwrap(), records.team(u16::from(club.0), club.1 as u16).unwrap());
            crate::transfers::offer_worth(&records, (&contract, &value), p, team, &terms).unwrap()
        };
        let (worth_seller, worth_bidder) = (worth_at((14, 84)), worth_at((59, 3)));
        // The two clubs must weigh his terms more than five per cent
        // apart, or the bands cannot tell whose club the dialog weighed at.
        assert!(20 * (worth_seller - worth_bidder).abs() >= worth_seller, "{worth_seller} vs {worth_bidder}");
        let base = Raise {
            player: 3262,
            seller: (14, 84),
            bidder: (59, 3),
            winner: Some((59, 3)),
            fee: worth_seller,
            mood: 0,
            patience: 1,
            terms,
            offered: terms,
        };
        // At his own worth: the 1.0 band lifts him two; weighed at the
        // bidder's club it would not.
        assert_eq!(raise_patience(&records, (&contract, &value), &base), 3);
        // Double the worth: past 1.6 one point off, and nought floors.
        let base = Raise { fee: 2 * worth_seller, patience: 0, ..base };
        assert_eq!(raise_patience(&records, (&contract, &value), &base), 0);
        // A mood dragging the worth under nought: the two-times ratio.
        let base = Raise { mood: i16::MIN, patience: 3, ..base };
        assert_eq!(raise_patience(&records, (&contract, &value), &base), 2);
    }

    /// A computer seller's silent make-good (`FUN_00769e12`): at not over
    /// a hundred and forty per cent of what the man's terms are worth at
    /// the winning bidder nothing moves; over it the seller signs him a
    /// fresh contract at his own club, salary and bonuses by half the
    /// ratio again, the salary kept to fifties — fee and contract run on.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and save A beside it"]
    fn a_computer_seller_raises_his_mans_pay_when_the_bid_doubles_his_worth() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR").map(std::path::PathBuf::from) else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let Ok(save) = a3_files::an3::Save::read(&dir.parent().unwrap().join("saves-kept").join("A.an3")) else {
            eprintln!("no A among the saves");
            return;
        };
        let mut records = Records::from_save(save).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let contract = crate::contract::ContractTables::load(&exe).unwrap();
        let value = crate::value::ValueTables::load(&exe).unwrap();
        let tables = (&contract, &value);
        let terms = crate::transfers::terms(&records, 3262);
        let (p, bidder) = (records.player(3262).unwrap(), records.team(59, 3).unwrap());
        let worth = crate::transfers::offer_worth(&records, tables, p, bidder, &terms).unwrap();
        let (p, seller) = (records.player(3262).unwrap(), records.team(14, 84).unwrap());
        let level = seller.level();
        let before = (p.salary(), p.appearance_bonus(), p.goal_bonus(), p.contract(), p.fixed_fee());
        let base = Raise {
            player: 3262,
            seller: (14, 84),
            bidder: (59, 3),
            winner: Some((59, 3)),
            fee: worth,
            mood: 0,
            patience: 4,
            terms,
            offered: terms,
        };
        // An offer at the worth itself: not over a hundred and forty per
        // cent, and nothing moves.
        assert!(!computer_raise(&mut records, tables, &mut crate::random::Random::from_state(12345, 67890), &base));
        let p = records.player(3262).unwrap();
        assert_eq!((p.salary(), p.appearance_bonus(), p.goal_bonus(), p.contract(), p.fixed_fee()), before);
        // Twice the worth: half the ratio again over the fresh terms his
        // own club signs him, the fifties the salary over a thousand keeps.
        let fresh = crate::free_agents::fresh_contract(&records, 3262, level, tables, &mut crate::random::Random::from_state(12345, 67890)).unwrap();
        let word = |at: usize| u16::from_le_bytes([fresh[at], fresh[at + 1]]);
        let scaled = |at: usize| crate::tickets::ftol(f64::from(word(at)) * 1.5) as u16;
        let mut salary = scaled(0);
        if salary > 1000 {
            salary = salary / 50 * 50;
        }
        let raise = Raise { fee: 2 * worth, ..base };
        assert!(computer_raise(&mut records, tables, &mut crate::random::Random::from_state(12345, 67890), &raise));
        let p = records.player(3262).unwrap();
        assert_eq!((p.salary(), p.appearance_bonus(), p.goal_bonus()), (salary, scaled(2), scaled(4)));
        assert_eq!((p.contract(), p.fixed_fee()), (before.3, before.4));
    }
}
