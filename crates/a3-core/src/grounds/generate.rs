//! A club's new grounds as the map generator lays them out
//! (`FUN_0057e09a` → `FUN_007c0064`; STADION-ANSICHT.md §4.2 in the RE
//! repo): the stadium's site, the club's land, the town and the country
//! round it, each from a template under `map_generator/`, some picked by
//! the C runtime's `rand()`, and the trees, rocks and flowers of the
//! templates each given a picture drawn from the game's own generator.
//!
//! Only the templates and the drawn pictures so far; where the lines land
//! on the grid (`FUN_007bf695`'s placement) is not ported.

use std::io;
use std::path::Path;

use a3_files::map_template::{self, Line};

use super::TYPES;
use crate::random::Random;
use crate::records::Records;

/// The C runtime's `rand()` (MSVC: `seed * 214013 + 2531011`, bits 16 to
/// 30), which the generator picks its templates with after
/// `srand(time(0))`. Not the game's own generator: that one it leaves
/// alone.
#[derive(Clone, Copy, Debug)]
pub struct Crt(u32);

impl Crt {
    /// `srand(seed)`.
    pub fn new(seed: u32) -> Self {
        Crt(seed)
    }

    /// `rand()`.
    pub fn rand(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.0 >> 16) & 0x7fff
    }
}

/// What the generator is told of the club's place: `FUN_007c0064`'s ten
/// parameters, which `FUN_0057e09a` takes from the club's stadium, its
/// i16 at +0x11e0 and the bits of its town at sub 0 +0x64.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// param_1: the large stadium site, `stadion1/gross.txt`.
    pub big_stadium: bool,
    /// param_2: the club's land, `Vereinsgelaende/%i.txt`.
    pub site: i32,
    /// param_3: the town, `stadt_0_bis_6/%i.txt`.
    pub town: i32,
    /// param_4: the city above, else nothing above by `rand()`.
    pub city_above: bool,
    /// param_5: the city to the left, else nothing there by `rand()`.
    pub city_left: bool,
    /// param_6: a castle.
    pub castle: bool,
    /// param_7: a fortress.
    pub fortress: bool,
    /// param_8: mountains below.
    pub mountains: bool,
    /// param_9: the motorway to the right.
    pub motorway: bool,
    /// param_10: the tower above.
    pub tower: bool,
}

/// The town's surroundings among the bits of the stadium's +0x64: the
/// city near (which side by the club's number), a castle, a fortress,
/// mountains below, the motorway right and the tower above, both of 0x10.
const CITY: u16 = 0x4;
const CASTLE: u16 = 0x4000;
const FORTRESS: u16 = 0x2000;
const MOUNTAINS: u16 = 0x1000;
const ROADS: u16 = 0x10;
/// Which stand looks make a stadium's site the large one (`DAT_00889f34`
/// by `FUN_0057c464`'s look): any stand past 6,000 weighted places, or a
/// dream stadium's look; no stand (0xff) reads 0 past the table.
const LARGE_LOOKS: [bool; 23] = {
    let mut t = [false; 23];
    let mut k = 0;
    while k < 20 {
        t[k] = k % 5 >= 2;
        k += 1;
    }
    t[20] = true;
    t[21] = true;
    t[22] = true;
    t
};
/// The club's class (team +0x875, the club object's i16 +0x11e0).
const CLASS: usize = 0x875;

impl Surroundings {
    /// What `FUN_0057e09a` tells the generator of a club: its stadium's
    /// first sub (`FUN_006381d3`, `FUN_00719074(0)`) — a dream stadium's
    /// site is the large one, a stadium's when one of its stands (2, 3, 1,
    /// 0) has a large look — the club's class for its land and its town,
    /// and the stadium's bits for the rest; the city near lies above for a
    /// club of an odd number (+0x103), to the left for an even one.
    pub fn of(records: &Records, country: u8, number: u16) -> Option<Self> {
        let sub = crate::stadium::subs(records, country, number)?.into_iter().next()?;
        let big_stadium = match sub.kind() {
            k if k >= 2 => true,
            1 => [2, 3, 1, 0].into_iter().any(|stand| {
                LARGE_LOOKS.get(usize::from(crate::stadium::stand_look(&sub, stand))).copied().unwrap_or(false)
            }),
            _ => false,
        };
        let class = i32::from(records.team(country.into(), number)?.get::<u8>(CLASS));
        let bits = sub.bits();
        let city = bits & CITY != 0;
        let even = number & 1 == 0;
        Some(Surroundings {
            big_stadium,
            site: class,
            town: class,
            city_above: city && !even,
            city_left: city && even,
            castle: bits & CASTLE != 0,
            fortress: bits & FORTRESS != 0,
            mountains: bits & MOUNTAINS != 0,
            motorway: bits & ROADS != 0,
            tower: bits & ROADS != 0,
        })
    }
}

/// A club's grounds when it is taken (`FUN_0057e09a`): kept ones stand as
/// they are (`FUN_0057e4f0` finds them among the ten cached), otherwise
/// the generator lays new ones out with `rand()` seeded `seed`
/// (`srand(time(0))`) and the game's generator drawing their pictures.
/// What it laid out, if anything; where the lines land on the grid and
/// the keeping (`FUN_0057e590`) are not ported.
pub fn new_grounds(
    records: &Records,
    game: &Path,
    (country, number): (u16, u16),
    seed: u32,
    random: &mut Random,
) -> io::Result<Option<Vec<Placed>>> {
    let Ok(country) = u8::try_from(country) else { return Ok(None) };
    if super::Grounds::of(records, country, number as i16).is_some() {
        return Ok(None);
    }
    let Some(place) = Surroundings::of(records, country, number) else { return Ok(None) };
    generate(game, &place, &mut Crt::new(seed), random).map(Some)
}

/// The templates `FUN_007c0064` reads, in its order, and whether the club
/// owns what they place (its `FUN_007bfcf7(name, 1)` for the stadium and
/// the club's land, 0 for the rest). The `rand()`s are taken as it takes
/// them: one for each side left to chance, two for above and right.
pub fn templates(place: &Surroundings, crt: &mut Crt) -> Vec<(String, bool)> {
    let mut names = Vec::new();
    let mut read = |name: String, owned: bool| names.push((format!("map_generator/{name}"), owned));
    read(format!("stadion1/{}.txt", if place.big_stadium { "gross" } else { "klein" }), true);
    read(format!("Vereinsgelaende/{}.txt", place.site), true);
    read(format!("stadt_0_bis_6/{}.txt", place.town), false);
    // a nothing by the low bit: 0 nichts1, 1 nichts0
    let nothing = |crt: &mut Crt| if crt.rand() & 1 == 0 { "nichts1" } else { "nichts0" };
    let left = if place.city_left { "citynaehe" } else { nothing(crt) };
    read(format!("citynaehe_links/{left}.txt"), false);
    let above = if place.city_above { "citynaehe" } else { nothing(crt) };
    read(format!("citynaehe_oben/{above}.txt"), false);
    let castle = match (place.castle, place.fortress) {
        (false, false) => "nichts",
        (false, true) => "burg",
        (true, false) => "schloss",
        (true, true) => "schlossburg",
    };
    read(format!("schlossburg/{castle}.txt"), false);
    read(format!("region_links/{}.txt", crt.rand() & 1), false);
    let two = |crt: &mut Crt| (crt.rand() & 1) + (crt.rand() & 1);
    let above = if place.tower { "turm".to_string() } else { two(crt).to_string() };
    read(format!("region_oben/{above}.txt"), false);
    let right = if place.motorway { "autobahn".to_string() } else { two(crt).to_string() };
    read(format!("region_rechts/{right}.txt"), false);
    let below = if place.mountains { "berge".to_string() } else { (crt.rand() & 1).to_string() };
    read(format!("region_unten/{below}.txt"), false);
    names
}

/// The kinds whose picture is drawn from their frames: trees, rocks,
/// flowers, palms, bushes and a statue, the snowy ones last. `FUN_007bf695`
/// tells them by a chain of compares with the ids `FUN_007bb71b`'s
/// builders store.
pub const DRAWN: [usize; 15] = [5, 6, 22, 32, 33, 47, 79, 80, 81, 82, 83, 84, 85, 86, 87];

/// A template's line as the generator takes it: the line, whether the
/// club owns it, and for the kinds of [`DRAWN`] the picture drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub line: Line,
    pub owned: bool,
    pub frame: Option<u32>,
}

/// The lines of one template with their pictures: a `rand(frames)` at
/// `0x07bf9b1` for every line of a drawn kind, in the file's order,
/// whether or not the building finds room.
pub fn draw_pictures(lines: &[Line], owned: bool, random: &mut Random) -> Vec<Placed> {
    lines
        .iter()
        .map(|&line| {
            let kind = usize::try_from(line.kind).ok().filter(|k| DRAWN.contains(k));
            let frame = kind.map(|k| random.below(u32::from(TYPES[k].frames)));
            Placed { line, owned, frame }
        })
        .collect()
}

/// A club's new grounds from the game directory's templates: every line
/// of them in `FUN_007c0064`'s order, with the pictures drawn.
pub fn generate(game: &Path, place: &Surroundings, crt: &mut Crt, random: &mut Random) -> io::Result<Vec<Placed>> {
    let mut placed = Vec::new();
    for (name, owned) in templates(place, crt) {
        let lines = map_template::read(game, &name)?;
        placed.extend(draw_pictures(&lines, owned, random));
    }
    Ok(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The new game's run: its club's place as the trace shows it.
    const TRACED: Surroundings = Surroundings {
        big_stadium: true,
        site: 1,
        town: 1,
        city_above: false,
        city_left: true,
        castle: false,
        fortress: false,
        mountains: false,
        motorway: true,
        tower: true,
    };

    #[test]
    fn the_templates_are_picked_as_the_original_picks_them_after_srand_1() {
        let mut crt = Crt::new(1);
        let names: Vec<String> = templates(&TRACED, &mut crt).into_iter().map(|(n, _)| n).collect();
        assert_eq!(
            names,
            [
                "stadion1/gross", "Vereinsgelaende/1", "stadt_0_bis_6/1", "citynaehe_links/citynaehe",
                "citynaehe_oben/nichts0", "schlossburg/nichts", "region_links/1", "region_oben/turm",
                "region_rechts/autobahn", "region_unten/0",
            ]
            .map(|n| format!("map_generator/{n}.txt"))
        );
        // MSVC's rand() after srand(1): 41, 18467, 6334, the next is 26500
        assert_eq!(crt.rand(), 26_500);
        // the drawn kinds' frames are the ranges the trace draws
        let frames: Vec<u8> = DRAWN.iter().map(|&k| TYPES[k].frames).collect();
        assert_eq!(frames, [21, 4, 2, 7, 2, 2, 5, 2, 5, 5, 4, 4, 21, 4, 2]);
    }

    /// The 4,721 pictures of the new game's grounds: the draws of caller
    /// `0x07bf9b1` in the oracle's new game, which end at the state the
    /// trace meets at its record 775208.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's trace from $ANSTOSS3_ORACLE"]
    fn a_new_clubs_grounds_draw_the_originals_pictures() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle trace of a new game among the saves: ANSTOSS3_DIR or ANSTOSS3_ORACLE is not set");
            return;
        };
        let Ok(trace) = std::fs::read(std::path::Path::new(&oracle).join("runs/new-game/draws.bin")) else {
            eprintln!("no oracle trace of a new game among the saves");
            return;
        };
        let at = |r: &[u8], i: usize| u32::from_le_bytes(r[i..i + 4].try_into().unwrap());
        let theirs: Vec<(u32, u32)> = trace
            .chunks_exact(48)
            .skip(770_224)
            .take(775_208 - 770_224)
            .filter(|r| r[12] == 0 && at(r, 0) == 0x07b_f9b1)
            .map(|r| (at(r, 4), at(r, 8)))
            .collect();
        assert_eq!(theirs.len(), 4_721);
        // the state before them: the one at 775208 stepped back once a draw
        let inverse = |a: i128, m: i128| {
            let (mut r, mut b, mut e) = (1i128, a, m - 2);
            while e > 0 {
                if e & 1 == 1 {
                    r = r * b % m;
                }
                b = b * b % m;
                e >>= 1;
            }
            r
        };
        let (m1, m2) = (2_147_483_563i128, 2_147_483_399i128);
        let (i1, i2) = (inverse(40_014, m1), inverse(40_692, m2));
        let (mut s1, mut s2) = (2_847_276i128, 1_767_428_961i128);
        for _ in 0..theirs.len() {
            s1 = s1 * i1 % m1;
            s2 = s2 * i2 % m2;
        }
        let mut random = Random::from_state(s1 as i64, s2 as i64);
        crate::random::record(true);
        let placed = generate(Path::new(&game), &TRACED, &mut Crt::new(1), &mut random).unwrap();
        let ours: Vec<(u32, u32)> = crate::random::recorded().iter().map(|d| (d.range, d.result)).collect();
        crate::random::record(false);
        let off = ours.iter().zip(&theirs).position(|(a, b)| a != b);
        assert_eq!((ours.len(), off), (theirs.len(), None), "the first picture off: {off:?}");
        assert_eq!(random, Random::from_state(2_847_276, 1_767_428_961));
        assert_eq!(placed.iter().filter(|p| p.frame.is_some()).count(), 4_721);
    }
}
