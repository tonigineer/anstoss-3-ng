//! The staff's season end (`FUN_006b5a01`, behind the transfer list's
//! close of the season): in each played country the co-trainers of its
//! band of the pool grow or fade with their age, the old free ones retire
//! for a new man, and the band's ratings are balanced (`FUN_006b5a95`,
//! `FUN_006b6000`); then each country's twenty goalkeeper trainers grow,
//! fade and retire alike (`FUN_006b676c`, `FUN_006b6663`). The clubs'
//! hiring behind it, `FUN_0040925d`, is [`crate::staff_hires`].
//!
//! The legends a retiring man would hand his place to (`0x8e0f78`,
//! `0x8e1d88`) stand empty in the original — [`crate::rollover`] notes
//! none — so every retiree is the new man of `FUN_0066e374`'s and
//! `FUN_0066e4e7`'s ends: born 30 years back (a goalkeeper trainer 35
//! before the season's year) at the least ratings.

use crate::random::Random;
use crate::records::Records;
use crate::staff_market::{CO_FIRST, CO_PAST, CO_POOL, KEEPER_POOL, edit};

/// A pool block's fields (the copy's +6, +7, +0xa, +0xe, +0xf, +0x16,
/// +0x20 of `FUN_006317c6`): his competence and second rating, his
/// birthday (day, month, year), contract years, a byte and a word the
/// season end clears, and a byte that keeps an old man from retiring.
const COMPETENCE: usize = 0x04;
const SECOND_RATING: usize = 0x05;
const BORN: usize = 0x08;
const YEARS: usize = 0x0c;
const CLEARED_BYTE: usize = 0x0d;
const CLEARED_WORD: usize = 0x16;
const STAYING: usize = 0x2e;

const CO_LAST: i16 = 1499;
const RATING_MOST: i8 = 15;
/// A free man past 65 and a draw of three retires (`FUN_006b5a95`); the
/// new man is born this many years before today's year (`DAT_00b5cbde`).
const RETIRE_AGE: i32 = 0x41;
const RETIRE_DIE: u32 = 3;
const NEW_MAN_AGE: i16 = 0x1e;
/// Under 45 his main rating grows by one, past 60 it fades by one, each
/// at a draw of a hundred under 20.
const YOUNG: i32 = 0x2d;
const OLD: i32 = 0x3c;
const MOVE_DIE: u32 = 100;
const MOVE_UNDER: u32 = 20;
/// The lesser rating stands at most this far below the main one.
const WITHIN: i8 = 5;

/// A country's goalkeeper trainers: twenty by its slot, from id one
/// (`FUN_006b6663`); under 45 one in two grows, past 55 one in five
/// fades down to five, past 65 a free one retires — born 35 years
/// before the season's start year (`DAT_00b5cbca`), at competence two
/// (`FUN_0066e4e7`).
const KEEPERS: i16 = 0x14;
const KEEPER_GROW_DIE: u32 = 2;
const KEEPER_OLD: i32 = 0x37;
const KEEPER_FADE_DIE: u32 = 5;
const KEEPER_FADE_LEAST: i8 = 5;
const NEW_KEEPER_AGE: i16 = 0x23;
const NEW_KEEPER: i8 = 2;

/// The staff's season end (`FUN_006b5a01`'s first two walks).
pub fn close_season(records: &mut Records, random: &mut Random) {
    let countries = crate::opponent::played_nations(records);
    for &country in &countries {
        close_co_trainers(records, country, random);
    }
    for &country in &countries {
        close_keepers(records, country, random);
    }
}

/// `FUN_0067582a` on a block's birthday: full years to today, one more
/// once his day of the year is reached, none below nought.
pub(crate) fn age(records: &Records, b: &[u8]) -> i32 {
    let [day, month, year] = records.globals.date().map(|w| i32::from(w as i16));
    let born = i32::from(i16::from_le_bytes([b[BORN + 2], b[BORN + 3]]));
    let years = year - born - 1;
    let (d, m) = (i32::from(b[BORN]), i32::from(b[BORN + 1]));
    if m < month || m == month && d <= day { years + 1 } else { years.max(0) }
}

fn set_born_year(b: &mut [u8], year: i16) {
    b[BORN + 2..BORN + 4].copy_from_slice(&year.to_le_bytes());
}

/// One of a band's two lists (`FUN_006b5a95`): its men by id with the
/// rating they are kept by and the other, the sum of those ratings and
/// how many stand at each.
#[derive(Default)]
struct Ratings {
    men: Vec<(i16, i8, i8)>,
    sum: i32,
    count: [i16; 16],
}

impl Ratings {
    fn push(&mut self, id: i16, value: i8, other: i8) {
        self.men.push((id, value, other));
        self.sum += i32::from(value);
        self.count[value as usize] += 1;
    }

    fn moved(&mut self, k: usize, by: i8) {
        let value = &mut self.men[k].1;
        self.count[*value as usize] -= 1;
        *value += by;
        self.count[*value as usize] += 1;
    }

    fn among(&self, values: std::ops::Range<usize>) -> i32 {
        self.count[values].iter().map(|&n| i32::from(n)).sum()
    }

    /// `FUN_006b6000`: a band too weak on average draws one in ten a
    /// rise that counts in the sum but, as the original has it, never
    /// reaches the man; one too strong draws one in ten down by one or
    /// two; with under ten men below five the middling five to nine go
    /// down one or two, four in five; with under ten in the middle those
    /// below come up and those above ten down, four in five; with under
    /// five at ten and more the middling six to nine come up.
    fn balance(&mut self, random: &mut Random) {
        let n = self.men.len() as i32;
        if n == 0 {
            return;
        }
        if self.sum < n * 6 {
            for k in 0..self.men.len() {
                if random.below(10) == 0 {
                    let value = self.men[k].1;
                    let by = (random.below(2) as i8 + 1).min(RATING_MOST - value);
                    self.sum += i32::from(by);
                }
            }
        }
        if self.sum > n * 10 {
            for k in 0..self.men.len() {
                if random.below(10) == 0 {
                    let by = (random.below(2) as i8 + 1).min(self.men[k].1);
                    self.moved(k, -by);
                    self.sum -= i32::from(by);
                }
            }
        }
        if self.among(0..5) < 10 {
            for k in 0..self.men.len() {
                if (5..10).contains(&self.men[k].1) && random.below(5) != 0 {
                    let by = random.below(2) as i8 + 1;
                    self.moved(k, -by);
                }
            }
        }
        if self.among(5..10) < 10 {
            for k in 0..self.men.len() {
                let value = self.men[k].1;
                if value < 5 {
                    if random.below(5) != 0 {
                        let by = random.below(2) as i8 + 1;
                        self.moved(k, by);
                    }
                } else if value > 9 && random.below(5) != 0 {
                    let by = random.below(2) as i8 + 1;
                    self.moved(k, -by);
                }
            }
        }
        if self.among(10..16) < 5 {
            for k in 0..self.men.len() {
                if (6..10).contains(&self.men[k].1) && random.below(5) != 0 {
                    let by = random.below(2) as i8 + 1;
                    self.moved(k, by);
                }
            }
        }
    }
}

/// `FUN_006b5a95`: each co-trainer of the country's band, his ratings
/// held to nought to 15, retires when free, old and not kept; then he is
/// listed by his greater rating (the competence where it stands above the
/// second), which grows or fades with his age; the season's byte and
/// word go to nought. The two lists balanced, every man takes his list's
/// rating, the other at most five below it.
fn close_co_trainers(records: &mut Records, country: u16, random: &mut Random) {
    let band = usize::from(records.countries.cup_system(usize::from(country)));
    let first = records.countries.get::<i16>(CO_FIRST + 2 * band);
    let past = records.countries.get::<i16>(CO_PAST + 2 * band);
    let year = records.globals.date()[2] as i16;
    let mut lists = [Ratings::default(), Ratings::default()];
    for id in first.max(1)..past.min(CO_LAST + 1) {
        let Some(mut b) = records.block(&format!("{CO_POOL}[{id}]")).map(<[u8]>::to_vec) else { continue };
        for at in [COMPETENCE, SECOND_RATING] {
            b[at] = (b[at] as i8).clamp(0, RATING_MOST) as u8;
        }
        if age(records, &b) > random.below(RETIRE_DIE) as i32 + RETIRE_AGE && b[YEARS] == 0 && b[STAYING] == 0 {
            set_born_year(&mut b, year - NEW_MAN_AGE);
            let (second, comp) = if b[SECOND_RATING] as i8 > b[COMPETENCE] as i8 { (2, 1) } else { (1, 2) };
            b[SECOND_RATING] = second;
            b[COMPETENCE] = comp;
        }
        let (comp, second) = (b[COMPETENCE] as i8, b[SECOND_RATING] as i8);
        let (list, at, other) =
            if comp > second { (0, COMPETENCE, second) } else { (1, SECOND_RATING, comp) };
        let age = age(records, &b);
        let mut value = b[at] as i8;
        if age < YOUNG && value < RATING_MOST && random.below(MOVE_DIE) < MOVE_UNDER {
            value += 1;
        }
        if age > OLD && value > 0 && random.below(MOVE_DIE) < MOVE_UNDER {
            value -= 1;
        }
        b[at] = value as u8;
        lists[list].push(id, value, other);
        b[CLEARED_BYTE] = 0;
        b[CLEARED_WORD..CLEARED_WORD + 2].fill(0);
        edit(records, CO_POOL, id, |block| block.copy_from_slice(&b));
    }
    for list in &mut lists {
        list.balance(random);
    }
    for (list, (main, minor)) in lists.iter().zip([(COMPETENCE, SECOND_RATING), (SECOND_RATING, COMPETENCE)]) {
        for &(id, value, other) in &list.men {
            let other = if value > other + WITHIN { value - WITHIN } else { other };
            edit(records, CO_POOL, id, |b| {
                b[main] = value as u8;
                b[minor] = other as u8;
            });
        }
    }
}

/// `FUN_006b6663`: the country's twenty goalkeeper trainers.
fn close_keepers(records: &mut Records, country: u16, random: &mut Random) {
    let first = i16::from(records.countries.slot(usize::from(country))) * KEEPERS + 1;
    let new_born = records.globals.start_year() as i16 - NEW_KEEPER_AGE;
    for id in first..first + KEEPERS {
        let Some(b) = records.block(&format!("{KEEPER_POOL}[{id}]")) else { continue };
        let age = age(records, b);
        edit(records, KEEPER_POOL, id, |b| {
            let comp = b[COMPETENCE] as i8;
            if age < YOUNG && random.below(KEEPER_GROW_DIE) == 0 && comp < RATING_MOST {
                b[COMPETENCE] = (comp + 1) as u8;
            }
            let comp = b[COMPETENCE] as i8;
            if age > KEEPER_OLD && random.below(KEEPER_FADE_DIE) == 0 && comp > KEEPER_FADE_LEAST {
                b[COMPETENCE] = (comp - 1) as u8;
            }
            if age > RETIRE_AGE && b[YEARS] == 0 {
                set_born_year(b, new_born);
                b[COMPETENCE] = NEW_KEEPER as u8;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Records {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap()
    }

    /// The pool as the season end leaves it, by the rule both the
    /// original's NewSeason000 and the replica's turn of SeasonEnd364
    /// keep: in the played bands every man's season byte and word at
    /// nought and his lesser rating within five of his greater, the old
    /// free men retired — born 30 years before the year, his names kept —,
    /// the rest born as before; the band outside the played countries as
    /// it was. The goalkeeper trainers past 65 and free start again at
    /// competence two, born in 1990, the others a point off at most.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_staff_age_and_retire_as_the_original() {
        let before = read("SeasonEnd364.an3");
        let theirs = read("NewSeason000.an3");
        let mut ours = read("SeasonEnd364.an3");
        let mut random = Random::new(5);
        crate::rollover::close_played(&mut ours, &mut random);
        crate::settlement::close_managers(&mut ours, &mut random);
        let walked: Vec<Vec<u8>> =
            (0..1500).map(|id| ours.block(&format!("{CO_POOL}[{id}]")).map_or_else(Vec::new, <[u8]>::to_vec)).collect();
        close_season(&mut ours, &mut random);
        let year = before.globals.date()[2] as i16;
        let born = |b: &[u8]| i16::from_le_bytes([b[BORN + 2], b[BORN + 3]]);
        let mut retired = [0; 2];
        for (k, r) in [&theirs, &ours].into_iter().enumerate() {
            for id in 1..1500i16 {
                let name = format!("{CO_POOL}[{id}]");
                let (x, y) = (before.block(&name).unwrap(), r.block(&name).unwrap());
                if id >= 930 {
                    if k == 1 {
                        assert_eq!(walked[id as usize], y, "{id} outside the played bands");
                    }
                    continue;
                }
                let (comp, second) = (y[COMPETENCE] as i8, y[SECOND_RATING] as i8);
                assert!((0..=15).contains(&comp) && (0..=15).contains(&second), "{k}: {id}");
                assert!((comp - second).abs() <= WITHIN, "{k}: {id} at {comp}/{second}");
                assert_eq!((y[CLEARED_BYTE], &y[CLEARED_WORD..CLEARED_WORD + 2]), (0, &[0, 0][..]), "{k}: {id}");
                assert_eq!(x[..COMPETENCE], y[..COMPETENCE], "{k}: {id}'s names");
                if born(y) != born(x) {
                    assert_eq!(born(y), year - NEW_MAN_AGE, "{k}: {id} born anew");
                    assert!(age(&before, x) > RETIRE_AGE, "{k}: {id} old");
                    let free = if k == 1 { walked[id as usize][YEARS] == 0 } else { x[YEARS] <= 1 };
                    assert!(free, "{k}: {id} free");
                    retired[k] += 1;
                }
            }
        }
        assert!(retired.iter().all(|&n| (40..70).contains(&n)), "retired {retired:?}");
        let mut keepers = [0; 2];
        for (k, r) in [&theirs, &ours].into_iter().enumerate() {
            for id in 1..101i16 {
                let name = format!("{KEEPER_POOL}[{id}]");
                let (x, y) = (before.block(&name).unwrap(), r.block(&name).unwrap());
                if age(&before, x) > RETIRE_AGE && x[YEARS] == 0 {
                    assert_eq!((born(y), y[COMPETENCE]), (1990, 2), "{k}: keeper {id}");
                    keepers[k] += 1;
                } else {
                    assert_eq!(born(y), born(x), "{k}: keeper {id}");
                    assert!((i16::from(y[COMPETENCE]) - i16::from(x[COMPETENCE])).abs() <= 1, "{k}: keeper {id}");
                }
            }
        }
        assert_eq!(keepers[0], keepers[1]);
        assert!(keepers[0] > 0);
    }

    /// A band's balance: too strong on average, one in ten loses a point
    /// or two; with few men below five the middling ones go down; too
    /// weak, the sum rises while no man's rating moves.
    #[test]
    fn a_band_is_balanced_as_the_original() {
        let band = |men: &[(i8, usize)]| {
            let mut r = Ratings::default();
            for &(value, n) in men {
                for _ in 0..n {
                    r.push(r.men.len() as i16, value, 0);
                }
            }
            r
        };
        let values = |r: &Ratings| r.men.iter().map(|m| m.1).collect::<Vec<_>>();
        let mut strong = band(&[(1, 10), (7, 10), (15, 30)]);
        let old = values(&strong);
        strong.balance(&mut Random::new(1));
        let new = values(&strong);
        assert!(new.iter().zip(&old).all(|(n, o)| (o - 2..=*o).contains(n) && *n >= 0));
        assert!(new != old, "some lose a point");
        assert_eq!(strong.sum, new.iter().map(|&v| i32::from(v)).sum::<i32>());
        let mut weak = band(&[(1, 20), (5, 10), (10, 5)]);
        let (old, sum) = (values(&weak), weak.sum);
        weak.balance(&mut Random::new(2));
        assert_eq!(values(&weak), old, "no man moves");
        assert!(weak.sum > sum, "the sum rises");
        let mut middling = band(&[(7, 30), (12, 5)]);
        middling.balance(&mut Random::new(3));
        let new = values(&middling);
        assert!(new[..30].iter().all(|v| (5..=7).contains(v)));
        assert!(new[..30].iter().filter(|&&v| v < 7).count() > 10);
        assert!(new[30..].iter().all(|&v| v == 12));
        assert_eq!(middling.count.iter().map(|&n| i32::from(n)).sum::<i32>(), 35);
    }
}
