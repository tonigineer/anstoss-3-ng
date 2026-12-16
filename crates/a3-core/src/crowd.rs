//! The crowd and the gate of a friendly or a tournament game
//! (`FUN_0078b26c`'s branch for the day's own matches, `FUN_0078d3e0`).
//!
//! The demand is the international tie's ([`crate::presale`]'s
//! `FUN_0078f369`) by the game's round index — 5 a friendly, a Turnier's
//! 3, 2 and 5 —, then a tenth off and halved, cut by how the two clubs'
//! classes stand to each other and by how many such games a human club has
//! played this season (its extra block's +0x2564, which each one counts).
//! The ground's stadium takes it: the visitors first into their own stand,
//! then everybody by four price shares over the stands in their orders —
//! the shares paired the wrong way round, an original quirk —; the gate at
//! fixed prices (10, 15, 20, 150; roofed places a third more), 0.86 of it,
//! 3 % off what pays. Afterwards the pitch wears, by a chance at the home
//! club's own ground.

use crate::presale::PresaleTables;
use crate::random::Random;
use crate::records::Records;
use crate::stadium::Sub;
use crate::tickets::weight;

/// The demand's factor by the round index (`0x8ad354`), the cut by the
/// season's such games so far (`0x8ad334`, seven at most).
const ROUND_FACTOR: [f32; 8] = [0.5, 0.55, 0.6, 0.7, 0.8, 0.9, 1.0, 1.0];
const PLAYED_CUT: [i32; 8] = [0, 5, 10, 20, 35, 50, 70, 80];
const PLAYED_MOST: i16 = 7;
/// The club's league prices (club +0x49c standing, +0x4a6 the seats of
/// the side stands), at least 5; the prices the gate is reckoned at:
/// standing, side seats, main seats, boxes; its class of the shares; the
/// part kept of what pays.
const PRICES: [usize; 2] = [0x49c, 0x4a6];
const LEAST_PRICE: i16 = 5;
const GATE_PRICES: [i16; 4] = [10, 15, 20, 150];
const REFERENCES: [i32; 4] = [15, 20, 40, 150];
const CLASS: i32 = 6;
const DEDUCTION: f64 = 3.0;
const GATE_PART: f32 = 0.86;
/// What a stand of a condition holds of its places (`0x8a7b50`).
const USABLE: [i32; 8] = [100, 100, 100, 100, 80, 50, 20, 0];
/// The sub-record's fields: the visitors' cap (a tenth of it), the boxes,
/// standing and seats of each stand, their age and building weeks, the
/// roofs, the pitch's wear, the home and the away fans' stands.
const AWAY_CAP: usize = 0x38;
const VIP: usize = 0x40;
const STANDING: usize = 0x48;
const SEATS: usize = 0x50;
const AGE: usize = 0x58;
const WEEKS: usize = 0x5c;
const ROOFS: usize = 0x60;
const WEAR: usize = 0x68;
const HOME_STAND: usize = 0x6a;
const AWAY_STAND: usize = 0x6b;
/// The stands' orders (`0x8ad388`, `0x8ad3b4`, `0x8ad400`): the visitors'
/// seat seekers, their boxes and standing, everybody's by their stand.
const AWAY_SEATS: [[usize; 4]; 4] = [[2, 3, 1, 0], [2, 3, 0, 1], [2, 1, 0, 3], [3, 1, 0, 2]];
const AWAY_OTHERS: [[usize; 4]; 4] = [[2, 0, 1, 3], [2, 0, 1, 3], [2, 0, 1, 3], [3, 0, 1, 2]];
const BY_STAND: [[usize; 4]; 4] = [[0, 1, 3, 2], [0, 1, 3, 2], [2, 0, 1, 3], [3, 0, 1, 2]];
const MAIN: [usize; 2] = [0, 1];
const SIDES: [usize; 2] = [2, 3];
/// The pitch's chance to wear by the home club's index (club +0x301);
/// past the table always.
const WEAR_INDEX: usize = 0x301;
const WEAR_CHANCES: [i32; 3] = [72, 59, 50];
/// The sub-record the stadium is stored back to (team +0x879).
const STORED_SUB: usize = 0x879;

/// What the ground took: everybody it holds, the paying gate, the gate
/// before the deduction, the home fans and the visitors, by stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Gate {
    pub crowd: i32,
    pub gate: i32,
    pub gross: i32,
    pub home: i32,
    pub away: i32,
    pub stands: [i32; 4],
}

fn word(sub: &Sub, at: usize) -> i32 {
    i32::from(u16::from_le_bytes([sub.0[at], sub.0[at + 1]]))
}

/// The ground's stands as the fill reads them.
struct Ground<'a> {
    sub: &'a Sub,
    m: [[i32; 4]; 8],
    prices: [i16; 4],
    /// Whether the places filled count among the paying rows too (the
    /// fillers' last argument; the season tickets' do not).
    paying: bool,
    /// What the matchday's mark makes of every price at the gate (the
    /// reckoning's +0x28 into `0x8a7b30`); a game without one 1.
    mark: f32,
}

impl Ground<'_> {
    fn open(&self, s: usize) -> bool {
        self.sub.0[WEEKS + s] == 0
    }

    fn usable(&self, at: usize, s: usize) -> i32 {
        let condition = usize::from(self.sub.0[AGE + s] / 5).min(6);
        word(self.sub, at + 2 * s) * USABLE[condition] / 100
    }

    fn roofed(&self, s: usize) -> bool {
        word(self.sub, ROOFS) & (1 << s) != 0
    }

    /// A cell filled from `p` up to its places (`FUN_0078cb50` and kin);
    /// the paying rows counted with it.
    fn fill(&mut self, s: usize, col: usize, cap: i32, p: &mut i32) {
        if !self.open(s) {
            return;
        }
        let cell = self.m[s][col];
        if cell + *p < cap {
            self.m[s][col] = cell + *p;
            if self.paying {
                self.m[s + 4][col] += *p;
            }
            *p = 0;
        } else {
            if self.paying {
                self.m[s + 4][col] += cap - cell;
            }
            *p -= cap - cell;
            self.m[s][col] = cap;
        }
    }

    fn boxes(&mut self, s: usize, p: &mut i32) {
        let cap = self.usable(VIP, s);
        self.fill(s, 3, cap, p);
    }

    fn seats(&mut self, s: usize, p: &mut i32) {
        let cap = self.usable(SEATS, s);
        self.fill(s, seat_column(s), cap, p);
    }

    fn standing(&mut self, s: usize, p: &mut i32) {
        let cap = self.usable(STANDING, s);
        self.fill(s, 0, cap, p);
    }

    /// A side's fans over the stands from their own (`FUN_0078ceae`):
    /// `p[3]` to the boxes, `p[2]` to the main seats, `p[1]` to the side
    /// seats, `p[0]` to the standing, the rest wherever there is room.
    fn place(&mut self, p: &mut [i32; 4], side: usize) {
        let order = BY_STAND[side];
        for &s in &order {
            self.boxes(s, &mut p[3]);
        }
        for s in MAIN {
            self.seats(s, &mut p[2]);
        }
        for s in SIDES {
            self.seats(s, &mut p[1]);
        }
        for &s in &order {
            self.standing(s, &mut p[0]);
        }
        for j in (0..4).rev() {
            if p[j] != 0 {
                for &s in &order {
                    self.standing(s, &mut p[j]);
                }
                for s in MAIN {
                    self.seats(s, &mut p[j]);
                }
                for s in SIDES {
                    self.seats(s, &mut p[j]);
                }
                for &s in &order {
                    self.boxes(s, &mut p[j]);
                }
            }
        }
    }

    /// The gate of four rows (`FUN_00719c4c`): each cell by the mark's
    /// multiplier and its price, a roofed place not in a box a third
    /// more, summed in f32, 0.86 of it.
    fn gate(&self, rows: &[[i32; 4]]) -> i32 {
        let mut acc = 0f32;
        for (s, row) in rows.iter().enumerate() {
            for (c, &n) in row.iter().enumerate() {
                let roof = if self.roofed(s) && c < 3 { 4.0 } else { 3.0 };
                let x = f64::from(n) * f64::from(self.mark) * f64::from(self.prices[c]) / 3.0 * f64::from(roof as f32);
                acc = (x + f64::from(acc)) as f32;
            }
        }
        (f64::from(acc) * f64::from(GATE_PART)) as i32
    }
}

/// The column a stand's seats count in: the main stands', the sides'.
fn seat_column(s: usize) -> usize {
    if s <= 1 { 2 } else { 1 }
}

/// The ground takes the home fans `h` and the visitors `a` (`FUN_0078d3e0`
/// with no season tickets and no free tickets, the day's mark plain).
pub(crate) fn fill(sub: &Sub, h: i32, a: i32) -> Gate {
    fill_at(sub, h, a, GATE_PRICES, CLASS, DEDUCTION)
}

/// The same at the game's own prices (the reckoning's +0x20 … +0x26:
/// standing, side seats, main seats, boxes), the class its shares weigh
/// (+0x2c) and the percent kept off what pays (+0x2a).
pub(crate) fn fill_at(sub: &Sub, h: i32, a: i32, prices: [i16; 4], class: i32, deduction: f64) -> Gate {
    fill_with(sub, h, a, prices, class, deduction, 0, 0, 1.0)
}

/// The season tickets' stands in their order of trying (`FUN_0078d3e0`'s
/// tables `0x8ad3f8`, `0x8ad3f4`, `0x8ad3a8`, `0x8ad3ac`): the boxes of
/// all four, the main stands' seats, the sides' seats, the standing of
/// all four.
const ALL: [usize; 4] = [0, 1, 2, 3];

/// The whole fill (`FUN_0078d3e0`): the visitors first, then — with
/// `season` tickets sold (the reckoning's +0x18) — their holders, who do
/// not pay at the gate: a twentieth to the boxes, two to the main
/// stands' seats, ten to the sides' seats and the rest standing, each
/// share then trying the others' places; then the places left by the
/// home share (the home fans less the holders) as above, the gate
/// reckoned, and last the `free` tickets the club gave away (+0x1c, club
/// +0x9e8) standing from the home stand on, after the gate. The home
/// fans taken count the holders and the free tickets placed. The gate
/// takes every price by the matchday's `mark` multiplier.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_with(sub: &Sub, h: i32, a: i32, prices: [i16; 4], class: i32, deduction: f64, season: i32, free: i32, mark: f32) -> Gate {
    let mut g = Ground { sub, m: [[0; 4]; 8], prices, paying: true, mark };
    let home_stand = usize::from(sub.0[HOME_STAND]).min(3);
    let mut away_stand = usize::from(sub.0[AWAY_STAND]).min(3);
    if home_stand == away_stand {
        away_stand = if home_stand & 2 == 0 { 1 - home_stand } else { 5 - home_stand };
    }
    let pct: f32 = if h == 0 {
        0.0
    } else if a == 0 {
        100.0
    } else {
        (f64::from(h.wrapping_mul(100)) / f64::from(h + a)) as f32
    };
    // The four shares' weights by the gate's prices.
    let c = f64::from(2 * class);
    let (wv, wm, ws) = ((c + 3.0) as f32, (c + 30.0) as f32, (c + 10.0) as f32);
    let wt = (((100.0 - f64::from(wv)) - f64::from(ws)) - f64::from(wm)) as f32;
    let w = |price: usize, base: f32| (f64::from(weight(prices[price], REFERENCES[price])) * f64::from(base)) as f32;
    let (wv, wm, ws, wt) = (w(3, wv), w(2, wm), w(1, ws), w(0, wt));
    // The visitors first, into their own stand, then on.
    let cap = i32::from_le_bytes(sub.0[AWAY_CAP..AWAY_CAP + 4].try_into().unwrap_or_default());
    let c8 = a.min(cap / 10);
    let mut seekers = (c8 << 1) / 5;
    let mut standers = c8 - seekers;
    let mut away = c8;
    let e = away_stand;
    if g.open(e) {
        let col = seat_column(e);
        let seats = g.usable(SEATS, e);
        let n = seekers.min(seats);
        g.m[e][col] = n;
        g.m[e + 4][col] = n;
        seekers -= n;
        let stand = g.usable(STANDING, e);
        let n = standers.min(stand);
        g.m[e][0] = n;
        g.m[e + 4][0] = n;
        standers -= n;
    }
    for s in AWAY_SEATS[e] {
        g.seats(s, &mut seekers);
    }
    for s in MAIN {
        g.standing(s, &mut seekers);
    }
    for s in AWAY_OTHERS[e] {
        g.boxes(s, &mut seekers);
    }
    for s in AWAY_OTHERS[e] {
        g.standing(s, &mut standers);
    }
    for s in MAIN {
        g.seats(s, &mut standers);
    }
    for s in AWAY_OTHERS[e] {
        g.boxes(s, &mut standers);
    }
    away -= standers + seekers;
    // The season tickets' holders, unpaid places (`param_2[2..6]`).
    let mut taken = 0;
    let mut holders = 0;
    if season > 0 {
        let side = season.wrapping_mul(10) / 20;
        let main = season.wrapping_shl(1) / 20;
        let boxes = season / 20;
        let standing = season - side - main - boxes;
        let (mut boxes, mut main, mut side, mut standing) = (boxes, main, side, standing);
        holders = boxes + main + side + standing;
        taken += holders;
        g.paying = false;
        for s in ALL {
            g.boxes(s, &mut boxes);
        }
        for s in MAIN {
            g.seats(s, &mut main);
        }
        for s in SIDES {
            g.seats(s, &mut side);
        }
        for s in ALL {
            g.standing(s, &mut standing);
        }
        // What found no place of its own tries the others'.
        for s in MAIN.into_iter().chain(SIDES) {
            g.seats(s, &mut boxes);
        }
        for s in ALL {
            g.standing(s, &mut boxes);
        }
        for s in ALL {
            g.boxes(s, &mut main);
        }
        for s in SIDES {
            g.seats(s, &mut main);
        }
        for s in ALL {
            g.standing(s, &mut main);
        }
        for s in ALL {
            g.boxes(s, &mut side);
        }
        for s in MAIN {
            g.seats(s, &mut side);
        }
        for s in ALL {
            g.standing(s, &mut side);
        }
        for s in ALL {
            g.boxes(s, &mut standing);
        }
        for s in MAIN.into_iter().chain(SIDES) {
            g.seats(s, &mut standing);
        }
        g.paying = true;
        taken -= boxes + main + side + standing;
    }
    // The places left, shared between the two sides.
    let left: i32 = (0..4)
        .filter(|&s| g.open(s))
        .map(|s| g.usable(VIP, s) + g.usable(SEATS, s) + g.usable(STANDING, s) - g.m[s].iter().sum::<i32>())
        .sum();
    let (rh, ra) = ((h - holders).max(0), (a - away).max(0));
    let mut ec = (f64::from(left) * f64::from(pct) / 100.0) as i32;
    let mut aw = left - ec;
    if ec > rh {
        aw += ec - rh;
        ec = rh;
    }
    if aw > ra {
        ec += aw - ra;
        aw = ra;
    }
    if ec > rh {
        ec = rh;
    }
    taken += ec;
    away += aw;
    let sum = (((f64::from(wv) + f64::from(wm)) + f64::from(ws)) + f64::from(wt)) as f32;
    let split = |n: i32| {
        let part = |x: f32| (f64::from(n) * f64::from(x) / f64::from(sum)) as i32;
        let (p0, p1, p2) = (part(wv), part(wm), part(ws));
        [p0, p1, p2, n - p0 - p1 - p2]
    };
    let (mut hp, mut ap) = (split(ec), split(aw));
    g.place(&mut hp, home_stand);
    g.place(&mut ap, away_stand);
    let gross = g.gate(&g.m[0..4]);
    let paying = g.gate(&g.m[4..8]);
    // The free tickets, after the gate: what they found of the places
    // counts among the home fans taken.
    let held = |g: &Ground| g.m[0..4].iter().flatten().sum::<i32>();
    if free > 0 {
        let before = held(&g);
        g.place(&mut [free, 0, 0, 0], 0);
        taken += held(&g) - before;
    }
    let stands: [i32; 4] = std::array::from_fn(|s| g.m[s].iter().sum());
    Gate {
        crowd: stands.iter().sum(),
        gate: (f64::from(paying) * (100.0 - deduction) / 100.0) as i32,
        gross,
        home: taken,
        away,
        stands,
    }
}

/// A European tie's share weights' class (club +0x11e0, team +0x875) and
/// the percent its gate keeps off what pays (`FUN_0078b26c`'s `local_15a`).
const EUROPEAN_CLASS: usize = 0x875;
const EUROPEAN_DEDUCTION: f64 = 5.0;

/// A European tie's take, the match's crowd, gate, gross and visitors
/// (+0x34, +0x38, +0x3c, +0x54; `FUN_0078b26c`'s last branch →
/// `FUN_0078d3e0`): the ground's first stadium takes the home fans and
/// the visitors at the record's prices, its shares weighed by the home
/// club's class, five percent off what pays. A foreign league's club
/// plays in its one stadium record ([`crate::stadium::foreign_block`]),
/// which the club object loads as its first (`FUN_00638335`) — before
/// the three of the played clubs' array, whose last entries a foreign
/// team's index also reaches (6/5 is team 265 of 268): the cup145 round
/// trip's five home clubs of countries not played book their gates
/// from it. Nothing is drawn.
pub(crate) fn european_gate(records: &Records, home: (u8, i16), ground: (u8, i16), [h, a]: [i32; 2], prices: [i16; 4]) -> Gate {
    let team = |c: (u8, i16)| u16::try_from(c.1).ok().and_then(|n| records.team(c.0.into(), n));
    let class = team(home).map_or(0, |t| i32::from(t.get::<u8>(EUROPEAN_CLASS)));
    let Ok(number) = u16::try_from(ground.1) else { return Gate::default() };
    let foreign = crate::stadium::foreign_block(records, ground.0, number).and_then(|b| records.block(&b));
    let first = match foreign {
        Some(record) => crate::stadium::Sub(record.to_vec()),
        None => match crate::stadium::subs(records, ground.0, number) {
            Some(mut subs) => subs.swap_remove(0),
            None => return Gate::default(),
        },
    };
    fill_at(&first, h, a, prices, class, EUROPEAN_DEDUCTION)
}

/// A club's season's cup takings (club +0x234), and where a human
/// manager notes the share he kept off a cup visitor's half: the sum and
/// the visitor by country and number (the manager object's +0x110, +0x10a
/// and +0x10c, `FUN_0069cc5c`; the record's +0x1c0, +0x1ba, +0x1bc).
const BOOKED_CUP: usize = 0x234 + crate::finances::CLUB_TO_TEAM;
const KEPT_SUM: usize = 0x1c0;
const KEPT_FROM: [usize; 2] = [0x1ba, 0x1bc];
/// A cup tie's kind: a first game that decides, and the stage of a final.
const SINGLE: u32 = 0x8008_0000;
const DECIDES: u32 = 0x0008_0000;
const FINAL_STAGE: i16 = 7;

/// A national cup tie's gate, the match's +0x38 (`FUN_0078b26c`'s branch
/// for the kinds 0x40000000 and 0x01000000 → `FUN_0078d3e0`): the
/// ground's first stadium takes the home fans and the visitors at the
/// day's prices, its shares weighed by the home club's class (+0x11e0),
/// the given percent off what pays. A single game that decides (0x80000
/// without the second game's bit) and is no final books half of it on
/// each club's cup takings (club +0x234) — where a human's home club
/// meets a computer's, its manager first keeps his cup share of the whole
/// gate off the visitor's half (`FUN_0069c962`: ftol of the gate as a
/// float times the share, never below nought) into his black cash box
/// (`FUN_0069c869`) and notes it and the visitor (`FUN_0069cc5c`); a
/// final on such a game books nothing; any other game the whole gate on
/// the home club. Nothing is drawn.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cup_gate(
    records: &mut Records,
    home: (u8, i16),
    away: (u8, i16),
    ground: (u8, i16),
    [h, a]: [i32; 2],
    prices: [i16; 4],
    deduction: i16,
    (kind, stage): (u32, i16),
) -> Gate {
    let number = |c: (u8, i16)| u16::try_from(c.1).ok();
    let class = number(home).and_then(|n| records.team(home.0.into(), n)).map_or(0, |t| i32::from(t.get::<u8>(EUROPEAN_CLASS)));
    let taken = number(ground)
        .and_then(|n| crate::stadium::subs(records, ground.0, n))
        .map(|subs| fill_at(&subs[0], h, a, prices, class, f64::from(deduction)))
        .unwrap_or_default();
    let gate = taken.gate;
    let book = |records: &mut Records, c: (u8, i16), money: i32| {
        if let Some(t) = number(c).and_then(|n| records.team_mut(c.0.into(), n)) {
            t.put::<i32>(BOOKED_CUP, t.get::<i32>(BOOKED_CUP).wrapping_add(money));
        }
    };
    if kind & SINGLE == DECIDES {
        if stage != FINAL_STAGE {
            book(records, home, gate / 2);
            let humans = |c: (u8, i16)| number(c).and_then(|n| records.team(c.0.into(), n)).map_or(0, |t| t.humans()[0]);
            let (host, guest) = (humans(home), humans(away));
            let mut kept = 0;
            if host > 0
                && guest == 0
                && let Some(m) = records.managers.get_mut(usize::from(host) - 1)
            {
                kept = ((gate as f32 as f64 * f64::from(m.cup_share_kept())) as i32).max(0);
                m.set_black_cash(m.black_cash().wrapping_add(kept));
                m.put::<i32>(KEPT_SUM, kept);
                m.put::<i16>(KEPT_FROM[0], i16::from(away.0));
                m.put::<i16>(KEPT_FROM[1], away.1);
            }
            book(records, away, gate / 2 - kept);
        }
    } else {
        book(records, home, gate);
    }
    taken
}

/// A supercup tie's gate, the match's +0x38 (`FUN_0078b26c`'s branch for
/// the kind 0x30000000 → `FUN_0078d3e0`): the ground's first stadium
/// takes both halves at the record's prices, its shares weighed by the
/// first side's club's class (+0x11e0) and the given percent off what
/// pays. The supercup books nothing on the clubs: its branch fills the
/// match's record and pays no one, where the cup's halves its gate onto
/// the clubs' cup takings. Nothing is drawn.
pub(crate) fn supercup_gate(records: &Records, home: (u8, i16), ground: (u8, i16), [h, a]: [i32; 2], prices: [i16; 4], deduction: i16) -> Gate {
    let class = u16::try_from(home.1)
        .ok()
        .and_then(|n| records.team(home.0.into(), n))
        .map_or(0, |t| i32::from(t.get::<u8>(EUROPEAN_CLASS)));
    let Ok(number) = u16::try_from(ground.1) else { return Gate::default() };
    let Some(subs) = crate::stadium::subs(records, ground.0, number) else { return Gate::default() };
    fill_at(&subs[0], h, a, prices, class, f64::from(deduction))
}

/// A league fixture's reckoning (`FUN_0078b26c`'s branch for kind 0):
/// the season tickets sold (club +0x22c), the free tickets given away
/// (club +0x9e8, team +0x25c, `FUN_0063b75a`), the percent kept off what
/// pays (club +0x494); the away club's tickets of its away support
/// (club +0x9ea, team +0x25e) and their price a started hundred
/// (`DAT_00a3b3d0`); the other costs they go to (club +0x2c0); the
/// league's takings (club +0x230).
const SEASON_TICKETS: usize = 0x22c + crate::finances::CLUB_TO_TEAM;
const FREE_TICKETS: usize = 0x25c;
const LEAGUE_DEDUCTION: usize = 0x494 + crate::finances::CLUB_TO_TEAM;
const AWAY_SUPPORT: usize = 0x25e;
const AWAY_SUPPORT_PRICE: i32 = 4000;
const OTHER_COSTS: usize = 0x2c0 + crate::finances::CLUB_TO_TEAM;
const BOOKED_LEAGUE: usize = 0x230 + crate::finances::CLUB_TO_TEAM;

/// A league fixture's gate as the walk's third loop books it
/// (`FUN_0078b26c`'s branch for kind 0, after the crowd
/// [`crate::presale::league_crowd`] asked for): the home club's first
/// stadium takes the home fans `h` and the visitors `a` at the day's
/// prices with the season tickets' holders and the free tickets
/// (`FUN_0078d3e0`, [`fill_with`]), its shares weighed by the home
/// club's class (club +0x11e0) and its percent off what pays, the gate
/// by the multiplier of the home club's mark for the `matchday`
/// (`FUN_00671b5a` at club +0x210) — on top of the marked prices a
/// computer club's day sells at, as the original reckons it. A human's
/// home club against a computer's keeps its manager's share of the gate
/// back for his black cash box, at most all of it and never below
/// nought (`FUN_0069c90c`, `FUN_0069c869`: ftol of the gate as a float
/// times the share); the rest goes to the league's takings. The away
/// club pays its away support's tickets — as many as the visitors asked
/// for at most — in hundreds at 4 000 each, and the count is cleared.
/// Nothing is drawn.
pub(crate) fn league_gate(records: &mut Records, home: (u8, i16), away: (u8, i16), [h, a]: [i32; 2], prices: [i16; 4], matchday: i32) -> Gate {
    let number = |c: (u8, i16)| u16::try_from(c.1).ok();
    let Some(team) = number(home).and_then(|n| records.team(home.0.into(), n)) else { return Gate::default() };
    let class = i32::from(team.get::<u8>(EUROPEAN_CLASS));
    let deduction = f64::from(team.get::<i16>(LEAGUE_DEDUCTION));
    let season = team.get::<i32>(SEASON_TICKETS);
    let free = i32::from(team.get::<i16>(FREE_TICKETS));
    let mark = crate::tickets::MARK_MULTIPLIERS[crate::tickets::matchday_mark(team, matchday)];
    let humans = |c: (u8, i16)| number(c).and_then(|n| records.team(c.0.into(), n)).map_or(0, |t| t.humans()[0]);
    let (host, guest) = (humans(home), humans(away));
    let taken = number(home)
        .and_then(|n| crate::stadium::subs(records, home.0, n))
        .map(|subs| fill_with(&subs[0], h, a, prices, class, deduction, season, free, mark))
        .unwrap_or_default();
    let kept = match (host, guest) {
        (h, 0) if h > 0 => records.managers.get(usize::from(h) - 1).map_or(0, |m| {
            ((taken.gate as f32 as f64 * f64::from(m.gate_kept())) as i32).max(0)
        }),
        _ => 0,
    };
    if kept > 0
        && let Some(m) = usize::from(host).checked_sub(1).and_then(|i| records.managers.get_mut(i))
    {
        m.set_black_cash(m.black_cash().wrapping_add(kept));
    }
    if let Some(t) = number(home).and_then(|n| records.team_mut(home.0.into(), n)) {
        let old = t.get::<i32>(BOOKED_LEAGUE);
        t.put::<i32>(BOOKED_LEAGUE, taken.gate.wrapping_sub(kept).wrapping_add(old));
    }
    if let Some(t) = number(away).and_then(|n| records.team_mut(away.0.into(), n)) {
        let support = i32::from(t.get::<i16>(AWAY_SUPPORT));
        let paid = if a < support { a / 100 } else { support / 100 };
        let old = t.get::<i32>(OTHER_COSTS);
        t.put::<i32>(OTHER_COSTS, paid.wrapping_mul(AWAY_SUPPORT_PRICE).wrapping_add(old));
        t.put::<i16>(AWAY_SUPPORT, 0);
    }
    taken
}

/// A club's class for the demand's cut (`FUN_006755b8` with
/// `FUN_0063e2df`): the main country's league, up to the third (England's
/// the fourth); every other country's club 0.
fn class(records: &Records, calendar: &crate::calendar::Calendar, (country, number): (u8, i16)) -> i32 {
    const ENGLAND: i16 = 16;
    let level = i32::from(crate::friendly::division(records, calendar, (country, number)));
    let main = records.globals.main_country();
    if i16::from(country) == main {
        level.min(if main == ENGLAND { 3 } else { 2 })
    } else {
        0
    }
}

/// A human club's games of the season outside the competitions
/// (`FUN_0069d5a7`): its extra block's +0x2564; a computer club none.
fn played(records: &Records, (country, number): (u8, i16)) -> i16 {
    let slot = u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)).map_or(0, |t| t.human());
    usize::from(slot).checked_sub(1).and_then(|s| records.extras.get(s)).map_or(0, |e| e.together())
}

fn count(records: &mut Records, (country, number): (u8, i16)) {
    let slot = u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)).map_or(0, |t| t.human());
    if let Some(extra) = usize::from(slot).checked_sub(1).and_then(|s| records.extras.get_mut(s)) {
        extra.set_together(extra.together().wrapping_add(1));
    }
}

/// The crowd and the gate of a game of the day's own list: the demand by
/// its round index cut as above, each human club counting the game, the
/// ground's first stadium filled, then its pitch worn — by the home club's
/// chance at its own ground (one draw), always at another's — and the
/// stadium stored back where the club keeps it. Beside the gate the home
/// fans and the visitors the cut demand asked the ground for, which the
/// crowd's lean weighs (`FUN_0078b26c`'s tail, [`crate::sim::crowd_lean`]).
pub(crate) fn gate(
    records: &mut Records,
    calendar: &crate::calendar::Calendar,
    tables: &PresaleTables,
    sides: ((u8, i16), (u8, i16), (u8, i16)),
    round: i16,
    random: &mut Random,
) -> (Gate, [i32; 2]) {
    asked(records, calendar, tables, sides, round, true, random)
}

/// The same, the classes' cut only where `classes` asks it: a hall's
/// forecast reads the classes from stack nothing set (`FUN_0064ce47`'s
/// record), the even case's quarter.
pub(crate) fn gate_cut(
    records: &mut Records,
    calendar: &crate::calendar::Calendar,
    tables: &PresaleTables,
    sides: ((u8, i16), (u8, i16), (u8, i16)),
    round: i16,
    classes: bool,
    random: &mut Random,
) -> Gate {
    asked(records, calendar, tables, sides, round, classes, random).0
}

fn asked(
    records: &mut Records,
    calendar: &crate::calendar::Calendar,
    tables: &PresaleTables,
    (home, away, ground): ((u8, i16), (u8, i16), (u8, i16)),
    round: i16,
    classes: bool,
    random: &mut Random,
) -> (Gate, [i32; 2]) {
    fn team(records: &Records, c: (u8, i16)) -> Option<&crate::records::Team> {
        u16::try_from(c.1).ok().and_then(|n| records.team(c.0.into(), n))
    }
    let prices = PRICES.map(|at| {
        team(records, home).map_or(0, |t| t.get::<i16>(at + crate::finances::CLUB_TO_TEAM)).max(LEAST_PRICE)
    });
    let (h, a) = crate::presale::match_demand(records, home, away, ground, prices, round, tables).unwrap_or((0, 0));
    let factor = f64::from(ROUND_FACTOR[round.clamp(0, 7) as usize]);
    let (mut h, mut a) = ((f64::from(h) * factor) as i32 / 2, (f64::from(a) * factor) as i32 / 2);
    let (lh, la) = if classes { (class(records, calendar, home), class(records, calendar, away)) } else { (0, 0) };
    let (mh, ma) = (played(records, home).min(PLAYED_MOST), played(records, away).min(PLAYED_MOST));
    count(records, home);
    count(records, away);
    (h, a) = match lh - la {
        -3 | -2 => (h / 10, a / 10),
        -1 => (h / 7, a / 7),
        0 => (h / 4, a / 4),
        1 => (h * 3 / 10, a * 3 / 10),
        _ => (h * 4 / 10, a * 4 / 10),
    };
    h -= h * PLAYED_CUT[mh.max(0) as usize] / 100;
    if PLAYED_CUT[ma.max(0) as usize] > 0 {
        a -= a * PLAYED_CUT[ma.max(0) as usize] / 100;
    }
    let Ok(number) = u16::try_from(ground.1) else { return (Gate::default(), [h, a]) };
    let Some(subs) = crate::stadium::subs(records, ground.0, number) else { return (Gate::default(), [h, a]) };
    let taken = fill(&subs[0], h, a);
    wear(records, home, ground, random);
    (taken, [h, a])
}

/// The nations without a played or foreign league whose grounds stand
/// among the national stadiums (`FUN_00638335`'s switch, a number
/// clamped into 200..=211), and their block there (`DAT_0089e480`, less
/// one: `0x1a2c2f8 + (k − 1) × 0xb40`).
const NATIONAL_GROUNDS: [(u8, usize); 10] =
    [(4, 12), (6, 13), (8, 14), (13, 15), (23, 16), (30, 17), (41, 18), (53, 19), (54, 20), (71, 21)];
const NATIONAL_STADIUMS: u32 = 0x1a2c2f8;
/// The stadium copy's size (+0x3c; the record's +0x5c, `FUN_00637f49`).
const SIZE: usize = 0x3c;

/// What a ground holds as the stadium copy reads it (`FUN_00638335` with
/// −1): a played or playable country's club's, a foreign league's from
/// its records ([`crate::presale::ground_capacity`]); a nation of the
/// ten without either its first national stadium; any other ground the
/// zeroed copy `0x1a2bf38` fills, which the replica holds empty.
pub(crate) fn ground_size(records: &Records, (nation, number): (u8, i16)) -> i32 {
    let count = records.countries.team_count(usize::from(nation));
    let played = records.globals.played(i16::from(nation)) || crate::opponent::PLAYABLE.contains(&u16::from(nation));
    let foreign = records.countries.kind(usize::from(nation)) == 2;
    if (played || foreign) && i32::from(number) < i32::from(count) {
        return crate::presale::ground_capacity(records, nation, number);
    }
    let Some(&(_, k)) = NATIONAL_GROUNDS.iter().find(|&&(n, _)| n == nation) else { return 0 };
    let stand = usize::try_from(number.clamp(200, 0xd3) - 200).unwrap_or(0);
    records
        .block(&format!("{NATIONAL_STADIUMS:#x}[{}][{stand}]", k - 1))
        .and_then(|b| b.get(SIZE..SIZE + 4))
        .map_or(0, |c| i32::from_le_bytes(c.try_into().unwrap()))
}

/// The crowd of a nations' match (`FUN_0078b26c` at 0x78c660, the kinds
/// 0x08000000, 0x04000000 and 0x02000000): the ground fills to what it
/// holds; a tournament's game splits it in halves, any other gives the
/// visitors its hundredths times ten and a throw under twenty
/// (0x78c765) and the home side the rest. The home fans and the
/// visitors. The ground's fill at its prices (`FUN_0078d3e0` with the
/// home side's class, +0x11e0 of the national club) waits with the
/// national clubs.
pub(crate) fn nations_fans(records: &Records, ground: (u8, i16), tournament: bool, random: &mut Random) -> [i32; 2] {
    let size = ground_size(records, ground);
    if tournament {
        return [size / 2, size / 2];
    }
    let visitors = (size / 100).wrapping_mul(10 + random.below(20) as i32);
    [size.wrapping_sub(visitors), visitors]
}

/// The pitch after a game on it (`FUN_0078b26c`'s tail, whatever its
/// branch): on the home club's own ground (`FUN_006782aa` of the match's
/// +0x28 against club +0x104/+0x103) it wears by a throw under its
/// chance (`DAT_008ad2c8` by club +0x301), on another always; the
/// stadium as the game found it goes back to the sub-record the ground
/// club names (`FUN_0063865c`), a foreign league's club's to its one
/// record ([`crate::stadium::foreign_block`]). The throw stands whether or
/// not the save keeps the ground's stadium, which a club of a country
/// neither played nor foreign lacks.
pub(crate) fn wear(records: &mut Records, home: (u8, i16), ground: (u8, i16), random: &mut Random) {
    fn team(records: &Records, c: (u8, i16)) -> Option<&crate::records::Team> {
        u16::try_from(c.1).ok().and_then(|n| records.team(c.0.into(), n))
    }
    let worn = if ground == home {
        let index = team(records, home).map_or(0, |t| t.get::<u8>(WEAR_INDEX + crate::finances::CLUB_TO_TEAM));
        let chance = WEAR_CHANCES.get(usize::from(index)).copied().unwrap_or(i32::MAX);
        (random.below(100) as i32) < chance
    } else {
        true
    };
    let Ok(number) = u16::try_from(ground.1) else { return };
    let Some(mut subs) = crate::stadium::subs(records, ground.0, number) else {
        // A foreign league's club keeps its one stadium apart.
        if let Some(block) = crate::stadium::foreign_block(records, ground.0, number)
            && let Some(record) = records.block_mut(&block)
            && worn
        {
            record[WEAR] = record[WEAR].wrapping_add(1);
        }
        return;
    };
    let mut sub = subs[0].clone();
    if worn {
        sub.0[WEAR] = sub.0[WEAR].wrapping_add(1);
    }
    let stored = team(records, ground).map_or(0, |t| usize::from(t.get::<u8>(STORED_SUB)));
    if let Some(at) = subs.get_mut(stored) {
        *at = sub;
        crate::stadium::store(records, ground.0, number, &subs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(cap: i32, vip: [u16; 4], standing: [u16; 4], seats: [u16; 4], age: [u8; 4], roofs: u16, stands: (u8, u8)) -> Sub {
        let mut b = vec![0u8; 0xd0];
        b[AWAY_CAP..AWAY_CAP + 4].copy_from_slice(&cap.to_le_bytes());
        for s in 0..4 {
            b[VIP + 2 * s..VIP + 2 * s + 2].copy_from_slice(&vip[s].to_le_bytes());
            b[STANDING + 2 * s..STANDING + 2 * s + 2].copy_from_slice(&standing[s].to_le_bytes());
            b[SEATS + 2 * s..SEATS + 2 * s + 2].copy_from_slice(&seats[s].to_le_bytes());
            b[AGE + s] = age[s];
        }
        b[ROOFS..ROOFS + 2].copy_from_slice(&roofs.to_le_bytes());
        (b[HOME_STAND], b[AWAY_STAND]) = stands;
        Sub(b)
    }

    /// Save A's Alten Försterei (sub 0, every stand roofed), as the spec
    /// works it through the original's steps: 15 000 home fans and 3 000
    /// visitors all in, the gate 250 738 before and 243 215 after the
    /// deduction; over capacity, 25 000 and 4 000 fill it to 22 012.
    #[test]
    fn the_alten_foersterei_takes_a_friendly() {
        let ground = sub(22012, [27, 0, 0, 0], [0, 6133, 6131, 6131], [3590, 0, 0, 0], [5; 4], 0xf, (0, 1));
        assert_eq!(fill(&ground, 15000, 3000), Gate {
            crowd: 18000,
            gate: 243215,
            gross: 250738,
            home: 15000,
            away: 3000,
            stands: [3617, 6133, 2119, 6131],
        });
        let full = fill(&ground, 25000, 4000);
        assert_eq!((full.crowd, full.home, full.away, full.gross, full.gate), (22012, 18012, 4000, 296743, 287840));
    }

    /// The spec's second ground: side stands aged to 80 % and 20 %, only
    /// the main stands roofed, the fans in the sides; with the right stand
    /// closed for building it holds 1 200 less.
    #[test]
    fn a_worn_ground_holds_less() {
        let mut ground =
            sub(30000, [500, 100, 0, 0], [2000, 4000, 6000, 6000], [8000, 3400, 0, 0], [0, 0, 20, 30], 0b11, (2, 3));
        let g = fill(&ground, 20000, 5000);
        assert_eq!((g.crowd, g.home, g.away, g.gross, g.gate), (24000, 19000, 5000, 459240, 445462));
        ground.0[WEEKS + 3] = 5;
        let g = fill(&ground, 20000, 5000);
        assert_eq!((g.home, g.away, g.gross, g.gate), (17800, 5000, 448920, 435452));
    }

    /// A league day's ground (`FUN_0078d3e0` with its reckoning's season
    /// and free tickets): four terraces of 5 000. The 1 000 visitors stand
    /// 600 in their stand and 400 in the home one; the 2 000 holders of
    /// the 6 000 home fans find standing beside them unpaid, the other
    /// 4 000 pay; the gate takes the 5 000 who paid, the gross all 7 000,
    /// both at the marked matchday's 1.25 and 0.86 of it; the 500 free
    /// tickets stand after the gate, in the away stand once the home one
    /// is full.
    #[test]
    fn season_and_free_tickets_stand_unpaid() {
        let ground = sub(10000, [0; 4], [5000; 4], [0; 4], [0; 4], 0, (0, 1));
        let g = fill_with(&ground, 6000, 1000, [10, 15, 20, 150], 0, 0.0, 2000, 500, 1.25);
        assert_eq!(g, Gate { crowd: 7500, gate: 53750, gross: 75250, home: 6500, away: 1000, stands: [5000, 2500, 0, 0] });
        // without them every home fan pays
        let g = fill_with(&ground, 6000, 1000, [10, 15, 20, 150], 0, 0.0, 0, 0, 1.0);
        assert_eq!((g.crowd, g.home, g.gate, g.gross), (7000, 6000, 60200, 60200));
    }
}
