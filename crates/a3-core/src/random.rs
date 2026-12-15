//! The game's random numbers: L'Ecuyer's combined generator, of whose
//! result the game takes the high bits.
//!
//! For comparing a run with the original's, the draws can be recorded —
//! each draw's range, result and the line that asked for it — and set
//! against the probe's trace of the original's draws (`tools/probe/
//! draws.py --replica`): where the two first part is where the replica's
//! order of draws leaves the original's.

use std::cell::Cell;
use std::panic::Location;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const M1: i64 = 2_147_483_563;
const M2: i64 = 2_147_483_399;

#[derive(Clone, Debug, PartialEq)]
pub struct Random {
    s1: i64,
    s2: i64,
}

impl Random {
    pub fn new(seed: u64) -> Self {
        let s1 = 1 + (seed % (M1 as u64 - 1)) as i64;
        let s2 = 1 + (seed.rotate_left(29) % (M2 as u64 - 1)) as i64;
        Self { s1, s2 }
    }

    /// A generator whose state the game sets itself, both halves. A
    /// recording starts afresh here: the run to compare starts where both
    /// generators were set alike.
    pub fn from_state(s1: i64, s2: i64) -> Self {
        with_draws(|draws| draws.clear());
        Self { s1, s2 }
    }

    /// The generator's state, both halves: what the game writes into its
    /// save as blocks `0x89dcc0` and `0x89dcc4` (`FUN_006ed31e`).
    pub fn state(&self) -> (i64, i64) {
        (self.s1, self.s2)
    }

    /// Original: FUN_0078a8f4, on the state at `DAT_0089dcc0`/`DAT_0089dcc4`.
    fn next(&mut self) -> i64 {
        self.s1 = 40_014 * self.s1 % M1;
        self.s2 = 40_692 * self.s2 % M2;
        let z = self.s1 - self.s2;
        if z < 1 { z + M1 - 1 } else { z }
    }

    /// A number below `n`; 0 when there is no choice.
    ///
    /// The choice is asked unsigned but divided signed (`ldiv` of the
    /// high bits by `n`): a range above `i32::MAX`, a negative total
    /// sign-extended, draws below its size taken positive.
    ///
    /// Original: FUN_0078a810
    #[track_caller]
    pub fn below(&mut self, n: u32) -> u32 {
        if n < 2 {
            return 0;
        }
        let result = ((self.next() >> 16) as i32 % n as i32) as u32;
        let at = Location::caller();
        with_draws(|draws| draws.push(Draw { range: n, result, at }));
        result
    }

    /// A shuffled row of `count` places: every place drawn again and
    /// again till it falls on a free one, which takes the next number
    /// (`count` draws at least, more for the falls already taken).
    ///
    /// Original: FUN_00675630, as a dialog's pictures use it.
    pub fn shuffle(&mut self, count: usize) -> Vec<i16> {
        let mut place = vec![-1; count];
        let mut next = 0;
        while next < count {
            let at = self.below(count as u32) as usize;
            if place[at] >= 0 {
                continue;
            }
            place[at] = i16::try_from(next).unwrap();
            next += 1;
        }
        place
    }
}

/// A draw as recorded: its range, its result and where it was asked for.
#[derive(Clone, Copy, Debug)]
pub struct Draw {
    pub range: u32,
    pub result: u32,
    pub at: &'static Location<'static>,
}

/// The recordings running, each a group's: a thread records for its
/// group, its own unless it [`join`]ed another's — the game cycle's
/// thread joins the group of the thread that started it, so a recording
/// started on the screens' side holds the cycle's draws too, and the
/// recordings of tests running side by side stay apart.
static DRAWS: Mutex<Vec<(u64, Vec<Draw>)>> = Mutex::new(Vec::new());
/// How many recordings run; with none, a draw takes no lock.
static RECORDINGS: AtomicUsize = AtomicUsize::new(0);
static NEXT_GROUP: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static GROUP: Cell<u64> = const { Cell::new(0) };
}

/// This thread's recording group.
pub fn group() -> u64 {
    GROUP.with(|g| {
        if g.get() == 0 {
            g.set(NEXT_GROUP.fetch_add(1, Ordering::Relaxed));
        }
        g.get()
    })
}

/// Records this thread's draws with the group `group` from now on.
pub fn join(group: u64) {
    GROUP.with(|g| g.set(group));
}

/// `f` on the draws this thread's group records, while it records.
fn with_draws<R>(f: impl FnOnce(&mut Vec<Draw>) -> R) -> Option<R> {
    if RECORDINGS.load(Ordering::Relaxed) == 0 {
        return None;
    }
    let group = group();
    let mut recordings = DRAWS.lock().ok()?;
    recordings.iter_mut().find(|(g, _)| *g == group).map(|(_, draws)| f(draws))
}

/// Starts recording every draw of this thread's group, or stops and
/// forgets them.
pub fn record(on: bool) {
    let group = group();
    let Ok(mut recordings) = DRAWS.lock() else { return };
    recordings.retain(|(g, _)| *g != group);
    if on {
        recordings.push((group, Vec::new()));
    }
    RECORDINGS.store(recordings.len(), Ordering::Relaxed);
}

/// The draws recorded so far, the recording going on.
pub fn recorded() -> Vec<Draw> {
    with_draws(|draws| draws.clone()).unwrap_or_default()
}

/// The recorded draws as text, a line each: range, result and the line
/// that drew, tab-separated.
pub fn draws_text(draws: &[Draw]) -> String {
    draws.iter().map(|d| format!("{}\t{}\t{}:{}\n", d.range, d.result, d.at.file(), d.at.line())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_below_their_bound() {
        let mut random = Random::new(12345);
        assert!((0..10_000).all(|_| random.below(7) < 7));
        assert_eq!(random.below(1), 0);
        let mut seen = [false; 7];
        (0..1000).for_each(|_| seen[random.below(7) as usize] = true);
        assert!(seen.iter().all(|&s| s));
    }

    /// The generator steps as the original's FUN_0078a8f4 does on its
    /// state: Schrage's 40014 and 40692 on 0x7fffffab and 0x7fffff07, the
    /// difference wrapped below one, its high bits taken.
    /// The shuffle on a fresh walk seed: `below(3)` drawing 1, 0, 0 and
    /// 2 — the third fall already taken, so the row reads [1, 0, 2].
    /// (The original's open-day ctor draws 1, 2, 0 from its 12345/67890;
    /// its two numbers reach the generator differently than the script's
    /// `now random` does, and what it really leaves in the state is a
    /// next step.)
    #[test]
    fn the_shuffle_places_over_the_falls() {
        let mut random = Random::from_state(12_345, 67_890);
        assert_eq!(random.shuffle(3), [1, 0, 2]);
        for count in [7usize, 4] {
            let row = random.shuffle(count);
            assert_eq!(row.len(), count);
            assert!((0..count).all(|n| row.iter().any(|&p| p == n as i16)));
        }
    }

    #[test]
    fn the_generator_steps_as_the_original() {
        let original = |s1: &mut i32, s2: &mut i32| -> i32 {
            *s1 = s1.wrapping_mul(0x9c4e).wrapping_add((*s1 / 0xd1a4).wrapping_mul(-0x7fffffab));
            if *s1 < 0 {
                *s1 = s1.wrapping_add(0x7fffffab);
            }
            *s2 = s2.wrapping_mul(0x9ef4).wrapping_add((*s2 / 0xce26).wrapping_mul(-0x7fffff07));
            if *s2 < 0 {
                *s2 = s2.wrapping_add(0x7fffff07);
            }
            let mut z = s1.wrapping_sub(*s2);
            if z < 1 {
                z = z.wrapping_add(0x7fffffaa);
            }
            z >> 16
        };
        let (mut s1, mut s2) = (123_456_789, 987_654_321);
        let mut replica = Random::from_state(i64::from(s1), i64::from(s2));
        for n in [2u32, 3, 7, 10, 100, 1000, 32768] {
            for _ in 0..1000 {
                assert_eq!(replica.below(n), original(&mut s1, &mut s2) as u32 % n);
            }
        }
    }
}
