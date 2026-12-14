//! The menu bar the game puts along the bottom of its main screens, its
//! `CLeiste`: a strip of symbols, which draws itself, with a tooltip for the
//! symbol the pointer rests on.

use bevy_math::Rect;
use image::{Rgba, RgbaImage, imageops};

use a3_files::bitmap_font::BitmapFont;
use a3_files::rch::{Control, Kind};

use crate::classic::{Paint, TEXT, fill};
use crate::pointer::{Geometry, Target};

/// The bar's pictures: as it stands, with a symbol pressed, lit — every
/// other symbol from a strip of its own — and greyed out.
pub const NORMAL: u16 = 1130;
pub const PRESSED: u16 = 1131;
pub const LIT: [u16; 2] = [1132, 2510];
pub const OFF: u16 = 1133;
pub const IMAGES: [u16; 5] = [NORMAL, PRESSED, LIT[0], LIT[1], OFF];
/// The national team's bar (`CLeisteNat`, its constructor `FUN_00683b8a`):
/// 0x46e as it stands, 0x46f pressed, 0x470 and 0xb96 lit, 0x471 greyed —
/// in the same order as [`IMAGES`]. It draws a lit symbol three pixels
/// wider on either side (`FUN_00683fd2`), the club's bar one.
pub const NATIONAL_IMAGES: [u16; 5] = [1134, 1135, 1136, 2966, 1137];
const LIT_MARGIN: f32 = 1.0;
const NATIONAL_LIT_MARGIN: f32 = 3.0;
/// Tooltips: their pale yellow, the room around their text, and how far
/// above what they explain.
const TIP_BACK: Rgba<u8> = Rgba([255, 255, 225, 255]);
const TIP_PADDING: i32 = 2;
const TIP_GAP: i32 = 2;

#[derive(Clone, Default, Debug)]
pub struct BarState {
    /// The symbol of the open screen, which shows pressed.
    pub chosen: usize,
    /// Symbols out of reach: greyed out, they do not answer.
    pub off: Vec<bool>,
    /// What the symbols say when the pointer rests on them.
    pub tips: Vec<String>,
    /// Whether it is the national team's bar, with its own pictures.
    pub national: bool,
}

impl BarState {
    /// Its pictures: as it stands, pressed, lit twice, greyed.
    pub fn images(&self) -> [u16; 5] {
        if self.national { NATIONAL_IMAGES } else { IMAGES }
    }

    pub fn item_on(&self, item: usize) -> bool {
        !self.off.get(item).copied().unwrap_or(false)
    }

    /// Its symbols as they stand, runs of those out of reach greyed, the
    /// open screen's pressed, and the one pointed at lit.
    pub(crate) fn draw(&self, frame: &mut RgbaImage, paint: &Paint) {
        let control = paint.control;
        let Kind::Bar { items } = &control.kind else { return };
        let (x, y) = (control.rect.min.x as i64, control.rect.min.y as i64);
        let [normal, pressed, lit_even, lit_odd, off] = self.images();
        // A symbol's part of a picture, from its top to its bottom: the
        // whole height for the club's, 2 to 0x1f for the national bar's.
        let rows = |r: Rect| (r.min.y.max(0.0) as u32, r.max.y.max(0.0) as u32);
        let part = |frame: &mut RgbaImage, image: u16, left: f32, right: f32, (top, bottom): (u32, u32)| {
            let Some(strip) = paint.image(image) else { return };
            let (left, right) = (left.max(0.0) as u32, (right as u32).min(strip.width()));
            let bottom = bottom.min(strip.height());
            if right > left && bottom > top {
                let piece = imageops::crop_imm(strip, left, top, right - left, bottom - top);
                imageops::overlay(frame, &piece.to_image(), x + i64::from(left), y + i64::from(top));
            }
        };
        if let Some(bar) = paint.image(normal) {
            imageops::overlay(frame, bar, x, y);
        }
        let mut item = 0;
        while item < items.len() {
            if self.item_on(item) {
                item += 1;
                continue;
            }
            let first = item;
            while item < items.len() && !self.item_on(item) {
                item += 1;
            }
            part(frame, off, items[first].rect.min.x, items[item - 1].rect.max.x, rows(items[first].rect));
        }
        if let Some(chosen) = items.get(self.chosen) {
            part(frame, pressed, chosen.rect.min.x, chosen.rect.max.x, rows(chosen.rect));
        }
        if let Some(Target::Option { control: c, item }) = paint.view.hovered
            && c == paint.index
            && item != self.chosen
            && let Some(lit) = items.get(item)
        {
            let margin = if self.national { NATIONAL_LIT_MARGIN } else { LIT_MARGIN };
            let image = if item % 2 == 0 { lit_even } else { lit_odd };
            part(frame, image, lit.rect.min.x - margin, lit.rect.max.x + margin, rows(lit.rect));
        }
    }

    pub(crate) fn targets(
        &self,
        index: usize,
        control: &Control,
        geometry: &dyn Geometry,
        out: &mut Vec<(Target, Rect)>,
    ) {
        let Kind::Bar { items } = &control.kind else { return };
        for item in (0..items.len()).filter(|&i| self.item_on(i)) {
            out.push((Target::Option { control: index, item }, geometry.bar(control, item)));
        }
    }
}

/// A symbol of the bar, in classic pixels.
pub fn symbol(control: &Control, item: usize) -> Rect {
    let Kind::Bar { items } = &control.kind else { return control.rect };
    let r = items.get(item).map_or(Rect::default(), |i| i.rect);
    Rect::from_corners(control.rect.min + r.min, control.rect.min + r.max)
}

/// A tooltip above a symbol, as Windows drew them: black on pale yellow in a
/// thin black frame.
pub(crate) fn draw_tip(frame: &mut RgbaImage, font: &BitmapFont, symbol: Rect, text: &str) {
    let width = font.width(text, false) as i32 + 2 * TIP_PADDING + 2;
    let height = font.height() as i32 + 2;
    let left = (symbol.min.x as i32).min(frame.width() as i32 - width).max(0);
    let top = symbol.min.y as i32 - height - TIP_GAP;
    fill(frame, left, top, width, height, TEXT);
    fill(frame, left + 1, top + 1, width - 2, height - 2, TIP_BACK);
    font.draw(frame, left + 1 + TIP_PADDING, top + 1, text, TEXT, false);
}
