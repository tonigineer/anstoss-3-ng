//! A menu that opens where a right click falls, as the game's `CPopupMenue`
//! (dialog 415, 120 pixels wide) draws one: light grey paper in a black
//! edge with a shadow to the right, an entry every 16 pixels. A blank entry
//! only makes room. It opens where the click fell, moved back onto the
//! 640×480 screen if it would stand off it (`FUN_006d20c5`); its entries
//! stay black under the pointer (`OnMouseMove_006d242e` does nothing).

use bevy_math::{Rect, Vec2};
use image::{Rgba, RgbaImage};

use a3_files::rch::Control;

use crate::classic::{Paint, TEXT, fill};
use crate::pointer::{Geometry, Target};

const WIDTH: f32 = 120.0;
const ENTRY: f32 = 16.0;
const PAPER: Rgba<u8> = Rgba([225, 216, 220, 255]);
const EDGE: Rgba<u8> = Rgba([0, 0, 0, 255]);
const SHADOW: Rgba<u8> = Rgba([125, 125, 125, 255]);
const SHADOW_WIDTH: i32 = 2;
/// The screen the menu is kept on (0x280 by 0x1e0).
const SCREEN: Vec2 = Vec2::new(640.0, 480.0);

#[derive(Clone, Default, Debug)]
pub struct MenuState {
    /// Where it opened, its top left; `None` while it is closed.
    pub at: Option<Vec2>,
    pub entries: Vec<String>,
}

/// Where entry `i` is of a menu opened at `at`: a row of 16 pixels, one in
/// from either side (`FUN_006d243b`).
pub(crate) fn entry(at: Vec2, i: usize) -> Rect {
    let top = at.y + ENTRY * i as f32;
    Rect::new(at.x + 1.0, top, at.x + WIDTH - 1.0, top + ENTRY)
}

/// The top left of a menu of `count` entries a click at `click` opens:
/// there, but moved right or down off a negative edge and left or up off the
/// screen's right or bottom (`CPopupMenue::FUN_006d20c5`, its size 120 by
/// 16 for each entry).
pub(crate) fn origin(click: Vec2, count: usize) -> Vec2 {
    let size = Vec2::new(WIDTH, ENTRY * count as f32);
    let mut at = click.max(Vec2::ZERO);
    let over = (at + size - SCREEN).max(Vec2::ZERO);
    at -= over;
    at
}

/// Where a right click on `on` fell: at the pointer if it lies there, else
/// in its middle, where a script's click falls.
pub(crate) fn clicked(pointer: Option<Vec2>, on: Rect) -> Vec2 {
    pointer.filter(|&p| on.contains(p)).unwrap_or(on.center())
}

impl MenuState {
    /// Opens the menu of `entries` where a click at `click` puts it.
    pub(crate) fn open(&mut self, click: Vec2, entries: Vec<String>) {
        self.at = Some(origin(click, entries.len()));
        self.entries = entries;
    }

    pub(crate) fn draw(&self, frame: &mut RgbaImage, paint: &Paint) {
        let Some(at) = self.at else { return };
        let height = (ENTRY * self.entries.len() as f32) as i32;
        let (x, y) = (at.x as i32, at.y as i32);
        fill(frame, x + WIDTH as i32, y + SHADOW_WIDTH, SHADOW_WIDTH, height, SHADOW);
        fill(frame, x, y, WIDTH as i32, height, EDGE);
        fill(frame, x + 1, y + 1, WIDTH as i32 - 2, height - 2, PAPER);
        let Some(font) = paint.font() else { return };
        // Each entry's text at its row's top left (`FUN_0079d255` with 3:
        // left, not centred upright), in black (`FUN_006d2226`).
        for (i, text) in self.entries.iter().enumerate() {
            let r = entry(at, i);
            font.draw(frame, r.min.x as i32, r.min.y as i32, text, TEXT, false);
        }
    }

    pub(crate) fn targets(
        &self,
        index: usize,
        _: &Control,
        geometry: &dyn Geometry,
        out: &mut Vec<(Target, Rect)>,
    ) {
        let Some(at) = self.at else { return };
        for (i, text) in self.entries.iter().enumerate() {
            if !text.trim().is_empty() {
                out.push((Target::Option { control: index, item: i }, geometry.map(entry(at, i))));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_stays_on_the_screen() {
        // Four entries, 64 pixels high, from a click low on the right.
        assert_eq!(origin(Vec2::new(600.0, 450.0), 4), Vec2::new(520.0, 416.0));
        assert_eq!(origin(Vec2::new(100.0, 200.0), 1), Vec2::new(100.0, 200.0));
        assert_eq!(origin(Vec2::new(-5.0, -3.0), 1), Vec2::ZERO);
        assert_eq!(entry(Vec2::new(520.0, 416.0), 3), Rect::new(521.0, 464.0, 639.0, 480.0));
    }
}
