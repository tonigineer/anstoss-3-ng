//! The kit editor (dialog 495, `CTrikotsatzEditorDlg`) behind the season
//! preparation's "Trikots" ([`a3_core::kits`]): the club's home kit on
//! the left, its away kit on the right, drawn over the dialog's two
//! players part by part — shorts, shirt, socks, the socks' rings and the
//! shirt's pattern, each a picture of its colour cut by its mask
//! (`FUN_0075c7d3`, `FUN_0075c685`). A click on a part steps its colour
//! on, a right click back (`OnLButtonDown`, `OnRButtonDown`); the two
//! option groups choose each kit's pattern and the two boxes its ringed
//! socks (`OnClicked_IDC_SATZ1_A`, `OnClicked_IDC_SATZ2_A`). OK writes
//! both kits into the club, and the preparation draws the home kit anew
//! (`CVorbereitung::FUN_005c84d2`).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use a3_core::kits::{self, Editor, Kit, PATTERNS};
use a3_files::rch::{Align, Control, Dialog, Kind};
use bevy_math::{Rect, Vec2};
use image::{Rgba, RgbaImage};

use super::squad::{own_team, own_team_mut};
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::controls::bitmap::Picture;
use crate::controls::options::NONE;
use crate::game::Game;
use crate::pointer::{Grip, Target};
use crate::view::View;

pub const KIT_EDITOR: u16 = a3_core::cycle::dialogs::KIT_EDITOR;

/// Each kit's pattern group and ringed socks' box (`IDC_SATZ1_A`,
/// `IDC_SATZ2_A`, `IDC_TRI_RINGELSOCKEN_SATZ1`, `…_SATZ2`).
const PATTERN_GROUPS: [u16; 2] = [4585, 4592];
const RINGS: [u16; 2] = [6226, 6227];
const OK: u16 = 1;
/// The picture the kits are drawn into, a bitmap of the replica's own
/// over the dialog's client area.
const PICTURE: u16 = 0xfe95;
const PICTURE_SIZE: (u32, u32) = (380, 300);

/// The parts' pictures by colour, white to wine red (`DAT_00834b14`
/// shirts, `DAT_00834adc` shorts, `DAT_00834a6c` socks, `DAT_00834aa4`
/// ringed socks).
const SHIRTS: [u16; 13] = [2119, 2124, 2130, 2132, 2127, 2129, 2122, 2128, 2131, 2126, 2125, 2123, 2121];
const SHORTS: [u16; 13] = [2211, 2215, 2221, 2223, 2218, 2220, 2213, 2219, 2222, 2217, 2216, 2214, 2212];
const SOCKS: [u16; 13] = [2224, 2228, 2234, 2236, 2231, 2233, 2226, 2232, 2235, 2230, 2229, 2227, 2225];
const RINGED_SOCKS: [u16; 13] = [3263, 3264, 3265, 3266, 3267, 3268, 3269, 3270, 3271, 3272, 3273, 3274, 3275];
/// The patterns' pictures by colour: vertical stripes (`DAT_00834b4c`),
/// hoops (`DAT_00834b84`), halves (`DAT_00834bbc`), shoulders
/// (`DAT_00834bf4`), the chest ring (`DAT_00834c2c`), sleeves
/// (`DAT_00834c64`), checks (`DAT_00834c9c`), the centre stripe
/// (`DAT_00834cd4`) and the sash (`DAT_00834d0c`).
const STRIPES: [u16; 13] = [2146, 2150, 2156, 2158, 2153, 2155, 2148, 2154, 2157, 2152, 2151, 2149, 2147];
const HOOPS: [u16; 13] = [2133, 2137, 2143, 2145, 2140, 2142, 2135, 2141, 2144, 2139, 2138, 2136, 2134];
const HALVES: [u16; 13] = [2159, 2163, 2169, 2171, 2166, 2168, 2161, 2167, 2170, 2165, 2164, 2162, 2160];
const SHOULDERS: [u16; 13] = [2172, 2176, 2182, 2184, 2179, 2181, 2174, 2180, 2183, 2178, 2177, 2175, 2173];
const CHEST_RING: [u16; 13] = [2185, 2189, 2195, 2197, 2192, 2194, 2187, 2193, 2196, 2191, 2190, 2188, 2186];
const SLEEVES: [u16; 13] = [2198, 2202, 2208, 2210, 2205, 2207, 2200, 2206, 2209, 2204, 2203, 2201, 2199];
const CHECKS: [u16; 13] = [3276, 3277, 3278, 3279, 3280, 3281, 3282, 3283, 3284, 3285, 3286, 3287, 3288];
const CENTRE: [u16; 13] = [3289, 3290, 3291, 3292, 3293, 3294, 3295, 3296, 3297, 3298, 3299, 3300, 3301];
const SASH: [u16; 13] = [3302, 3303, 3304, 3305, 3306, 3307, 3308, 3309, 3310, 3311, 3312, 3313, 3314];
/// The masks, white where a part's picture shows (`IDB_MASKE_TRIKOT` …
/// `IDB_STUTZEN_K_MASKE`, loaded into the editor's +0xdf4 … +0xe24).
const SHIRT_MASK: u16 = 3987;
const STRIPES_MASK: u16 = 3988;
const HOOPS_MASK: u16 = 3989;
const SHORTS_MASK: u16 = 3990;
const HALVES_MASK: u16 = 3991;
const SHOULDERS_MASK: u16 = 3992;
const CHEST_RING_MASK: u16 = 3993;
const SLEEVES_MASK: u16 = 3994;
const CENTRE_MASK: u16 = 3995;
const SASH_MASK: u16 = 3996;
const CHECKS_MASK: u16 = 3997;
const SOCKS_MASK: u16 = 3998;
const RINGS_MASK: u16 = 3999;

/// Where a kit's shirt, shorts and socks go, in the editor's client area:
/// the home kit's, the away kit's a pixel or two higher.
pub(crate) const HOME_AT: [(i64, i64); 3] = [(0xb, 0x36), (0x3f, 0x92), (0x56, 0xf0)];
const AWAY_AT: [(i64, i64); 3] = [(0xe9, 0x35), (0x11c, 0x90), (0x134, 0xef)];

/// The parts of a kit, its picture and mask, in the order the game draws
/// them: shorts, shirt, socks, the rings in the shorts' colour, and the
/// pattern — the halves over the shirt drawn once more, the shoulders
/// with the sleeves (`FUN_0075c7d3`, the preparation's `FUN_0075b90e`).
fn parts(kit: Kit) -> Vec<(usize, u16, u16)> {
    let colour = |table: &[u16; 13], c: u8| table.get(usize::from(c)).copied().unwrap_or(0);
    let (shirt, trim) = (colour(&SHIRTS, kit.shirt), |table: &[u16; 13]| colour(table, kit.trim));
    let mut parts = vec![(1, colour(&SHORTS, kit.shorts), SHORTS_MASK), (0, shirt, SHIRT_MASK)];
    parts.push((2, colour(&SOCKS, kit.socks), SOCKS_MASK));
    if kit.ringed {
        parts.push((2, colour(&RINGED_SOCKS, kit.shorts), RINGS_MASK));
    }
    // The halves draw the shirt in its own colour first.
    let pattern: &[(&[u16; 13], u16)] = match kit.pattern {
        1 => &[(&STRIPES, STRIPES_MASK)],
        2 => &[(&HOOPS, HOOPS_MASK)],
        3 => &[(&HALVES, HALVES_MASK)],
        4 => &[(&SHOULDERS, SHOULDERS_MASK), (&SLEEVES, SLEEVES_MASK)],
        5 => &[(&CHEST_RING, CHEST_RING_MASK)],
        6 => &[(&SLEEVES, SLEEVES_MASK)],
        7 => &[(&CENTRE, CENTRE_MASK)],
        8 => &[(&CHECKS, CHECKS_MASK)],
        9 => &[(&SASH, SASH_MASK)],
        _ => &[],
    };
    if kit.pattern == 3 {
        parts.push((0, shirt, SHIRT_MASK));
    }
    for &(table, mask) in pattern {
        parts.push((0, trim(table), mask));
    }
    parts
}

/// A kit drawn into `canvas` with its parts at `at`: each part's picture
/// where its mask is white (`FUN_0075c685`: the picture's alpha the
/// mask's inverted, then blended). A colour past the tables draws
/// nothing, as the game's empty entry loads no picture.
pub(crate) fn paint_kit(game: &Game, canvas: &mut RgbaImage, kit: Kit, at: [(i64, i64); 3]) {
    for (place, id, mask) in parts(kit) {
        let (Ok(picture), Ok(mask)) = (game.graphic(id), game.graphic(mask)) else { continue };
        let (left, top) = at[place];
        for (x, y, p) in picture.enumerate_pixels() {
            let shows = mask.get_pixel_checked(x, y).is_some_and(|m| m.0[0] >= 0x80);
            let (cx, cy) = (left + i64::from(x), top + i64::from(y));
            if shows && cx >= 0 && cy >= 0 && (cx as u32) < canvas.width() && (cy as u32) < canvas.height() {
                canvas.put_pixel(cx as u32, cy as u32, Rgba([p.0[0], p.0[1], p.0[2], 255]));
            }
        }
    }
}

/// A drawn picture's number, by what it shows.
pub(crate) fn picture_id(what: &str, kits: &[Kit]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    what.hash(&mut hasher);
    for kit in kits {
        kit.bytes().hash(&mut hasher);
    }
    hasher.finish()
}

/// The editor's picture over its client area.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&KIT_EDITOR) else { return };
    let origin = dialog.frame.map_or(Vec2::ZERO, |f| f.min);
    let (w, h) = (PICTURE_SIZE.0 as f32, PICTURE_SIZE.1 as f32);
    dialog.controls.push(Control {
        kind: Kind::Bitmap,
        rect: Rect::from_corners(origin, origin + Vec2::new(w, h)),
        align: Align::Left,
        text: String::new(),
        id: Some(PICTURE),
        font: a3_files::rch::PLAIN_FONT,
        ink: [0; 3],
    });
}

#[derive(Default)]
pub struct KitEditor {
    editor: Editor,
}

impl KitEditor {
    /// Both kits drawn anew.
    fn paint(&self, cx: &Cx, view: &mut View) {
        let mut canvas = RgbaImage::new(PICTURE_SIZE.0, PICTURE_SIZE.1);
        for (kit, at) in self.editor.kits.into_iter().zip([HOME_AT, AWAY_AT]) {
            paint_kit(cx.game, &mut canvas, kit, at);
        }
        let id = picture_id("editor", &self.editor.kits);
        if let Some(bitmap) = control(cx.dialog, PICTURE).and_then(|c| view.bitmap_mut(c)) {
            bitmap.picture = Some(Picture::drawn(id, canvas));
            bitmap.pointed = true;
        }
    }

    /// Kit `k`'s group and box as they stand, handed to its handler.
    fn choose(&mut self, cx: &Cx, view: &View, k: usize) {
        let chosen = control(cx.dialog, PATTERN_GROUPS[k]).and_then(|c| view.options(c)).map_or(NONE, |o| o.chosen);
        let pattern = u8::try_from(chosen).ok().filter(|&p| p < PATTERNS);
        let ringed = control(cx.dialog, RINGS[k]).and_then(|c| view.check(c)).is_some_and(|b| b.checked);
        self.editor.choose(k, pattern, ringed);
    }
}

impl Screen for KitEditor {
    fn ids(&self) -> &[u16] {
        &[KIT_EDITOR]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let kits = own_team(cx).map(kits::kits).unwrap_or_default();
        self.editor = Editor::open(kits);
        for (k, kit) in kits.iter().enumerate() {
            if let Some(group) = control(dialog, PATTERN_GROUPS[k]).and_then(|c| view.options_mut(c)) {
                group.chosen = if kit.pattern < PATTERNS { usize::from(kit.pattern) } else { NONE };
            }
            if let Some(check) = control(dialog, RINGS[k]).and_then(|c| view.check_mut(c)) {
                check.checked = kit.ringed;
            }
        }
        self.paint(cx, view);
        let id = |c: usize| dialog.controls[c].id.unwrap_or(0);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => id(c) == OK,
            Target::Option { control: c, .. } => PATTERN_GROUPS.contains(&id(c)),
            Target::Check(c) => RINGS.contains(&id(c)),
            Target::Point { control: c, .. } => id(c) == PICTURE,
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id.unwrap_or(0);
        match target {
            Target::Option { control: c, .. } | Target::Check(c) => {
                let Some(k) = PATTERN_GROUPS.iter().chain(&RINGS).position(|&g| g == id(c)) else {
                    return Outcome::Stay;
                };
                self.choose(cx, view, k % 2);
            }
            Target::Point { control: c, x, y } if id(c) == PICTURE => {
                if !self.editor.click(x.into(), y.into(), false) {
                    return Outcome::Stay;
                }
            }
            Target::Menu(Grip::Point { control: c, x, y }) if id(c) == PICTURE => {
                if !self.editor.click(x.into(), y.into(), true) {
                    return Outcome::Stay;
                }
            }
            // OK writes both kits (`OnClicked_IDC_SAISONS_EINST_TRIKOTS`).
            Target::Button(c) if id(c) == OK => {
                let kits = self.editor.kits;
                if let Some(team) = own_team_mut(cx) {
                    kits::write(team, kits);
                }
                return Outcome::Close(Reply::Ok);
            }
            _ => return Outcome::Stay,
        }
        self.paint(cx, view);
        Outcome::Stay
    }
}
