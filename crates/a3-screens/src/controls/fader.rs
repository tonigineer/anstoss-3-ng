//! Faders, the game's sliders (`CMySchieber`): a small picture, the
//! handle, that stands higher or lower in the control by its value — or,
//! in the lying ones, further left or right. A click before the handle
//! takes one off, after it adds one (`OnLButtonDown_007ab7e0`, page up
//! and down). Without the style's bit 8 the picture is a bar instead,
//! shown from the control's start as far as the value reaches, and a
//! click sets the value where it falls.

use bevy_math::{Rect, Vec2};
use image::{RgbaImage, imageops};

use a3_files::rch::{Control, Kind};

use super::spin::Value;
use crate::classic::{Paint, paste};
use crate::pointer::{Geometry, Target};

/// How high the handle is: the game takes it from its picture, and the
/// only faders' (2518, `scroller/schieberGruen.bmp`) is this high.
const HANDLE_HEIGHT: f32 = 6.0;

/// The handle's picture, and whether the fader stands or lies.
fn handle(control: &Control) -> Option<(u16, bool)> {
    match control.kind {
        Kind::Fader { handle, upright, .. } => Some((handle, upright)),
        _ => None,
    }
}

/// The style's bit of a moving handle (+0xf4).
const MOVING: u16 = 8;
/// A click this near a lying bar's end sets its most.
const END_SNAP: f32 = 5.0;

/// Whether the picture is a bar shown up to the value.
fn filled(control: &Control) -> bool {
    matches!(control.kind, Kind::Fader { style, .. } if style & MOVING == 0)
}

/// How far a bar reaches (`FUN_007abbb9`: the value times the control's
/// length over the range, the value not less its least).
fn bar_on(value: &Value, length: f32) -> u32 {
    let (min, max) = value.range;
    if max <= min {
        return 0;
    }
    (i64::from(value.value) * length as i64 / i64::from(max - min)).max(0) as u32
}

/// The value a click on a bar sets (`FUN_007abb56`): as far along as it
/// falls, its most near a lying bar's end.
fn bar_value(value: &Value, along: f32, length: f32, upright: bool) -> i32 {
    let (min, max) = value.range;
    let along = if !upright && along >= length - END_SNAP { length } else { along };
    if length < 1.0 {
        return min;
    }
    (along as i64 * i64::from(max - min) / length as i64) as i32 + min
}

/// How far along its track the handle sits: as far as the value is in
/// its range (`FUN_007abbb9`), in whole pixels rounded down.
fn handle_on(value: &Value, size: f32, track: f32) -> f32 {
    let (min, max) = value.range;
    let track = (track - size) as i64;
    let on = if max > min {
        (i64::from(value.value - min) * track).div_euclid(i64::from(max - min))
    } else {
        0
    };
    on as f32
}

pub(crate) fn graphics(control: &Control) -> (Vec<u16>, bool) {
    (handle(control).map(|(id, _)| id).into_iter().collect(), false)
}

pub(crate) fn draw(value: &Value, frame: &mut RgbaImage, paint: &Paint) {
    let control = paint.control;
    let Some((id, upright)) = handle(control) else { return };
    let Some(picture) = paint.image(id) else { return };
    if filled(control) {
        // The picture's start as far as the value reaches, from the
        // control's corner (`FUN_007ab5e7`'s `FUN_0079bf19`).
        let r = control.rect;
        let (w, h) = (picture.width().min(r.width() as u32), picture.height().min(r.height() as u32));
        let (w, h) = if upright { (w, bar_on(value, r.height()).min(h)) } else { (bar_on(value, r.width()).min(w), h) };
        if w > 0 && h > 0 {
            paste(frame, &imageops::crop_imm(picture, 0, 0, w, h).to_image(), r.min);
        }
        return;
    }
    let (r, size) = (control.rect, if upright { picture.height() } else { picture.width() });
    let on = handle_on(value, size as f32, if upright { r.height() } else { r.width() });
    let at = if upright {
        r.min + Vec2::new(0.0, on)
    } else {
        r.min + Vec2::new(on, (r.height() - picture.height() as f32) / 2.0)
    };
    paste(frame, picture, at);
}

/// Before the handle and after it.
pub(crate) fn targets(
    value: &Value,
    index: usize,
    control: &Control,
    geometry: &dyn Geometry,
    out: &mut Vec<(Target, Rect)>,
) {
    let (r, size) = (control.rect, HANDLE_HEIGHT);
    let upright = matches!(control.kind, Kind::Fader { upright: true, .. });
    if filled(control) {
        // Each stretch of the bar where a click sets the same value.
        let length = if upright { r.height() } else { r.width() };
        let mut from = 0.0;
        while from < length {
            let set = bar_value(value, from, length, upright);
            let mut to = from + 1.0;
            while to < length && bar_value(value, to, length, upright) == set {
                to += 1.0;
            }
            let rect = if upright {
                Rect::new(r.min.x, r.min.y + from, r.max.x, r.min.y + to)
            } else {
                Rect::new(r.min.x + from, r.min.y, r.min.x + to, r.max.y)
            };
            let shown = Control { rect, ..control.clone() };
            out.push((Target::SliderAt { control: index, value: set }, geometry.rect(&shown)));
            from = to;
        }
        return;
    }
    let (before, after) = if upright {
        let on = r.min.y + handle_on(value, size, r.height());
        (
            Rect::new(r.min.x, r.min.y, r.max.x, on),
            Rect::new(r.min.x, on + size, r.max.x, r.max.y),
        )
    } else {
        let on = r.min.x + handle_on(value, size, r.width());
        (
            Rect::new(r.min.x, r.min.y, on, r.max.y),
            Rect::new(on + size, r.min.y, r.max.x, r.max.y),
        )
    };
    for (rect, up) in [(before, false), (after, true)] {
        if (if upright { rect.height() } else { rect.width() }) > 0.0 {
            let shown = Control { rect, ..control.clone() };
            out.push((Target::SliderStep { control: index, up }, geometry.rect(&shown)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The match screen's speed of play, 65 pixels for 0 to 40: the bar
    /// reaches 8 pixels at 5, the whole at 40; a click 9 pixels in sets
    /// 5, one in the last five pixels the most.
    #[test]
    fn a_bar_reaches_as_far_as_its_value_and_a_click_sets_it() {
        let value = |v: i32| Value { value: v, range: (0, 40), handle: None };
        assert_eq!(bar_on(&value(5), 65.0), 8);
        assert_eq!(bar_on(&value(13), 65.0), 21);
        assert_eq!(bar_on(&value(40), 65.0), 65);
        assert_eq!(bar_value(&value(0), 9.0, 65.0, false), 5);
        assert_eq!(bar_value(&value(0), 61.0, 65.0, false), 40);
        assert_eq!(bar_value(&value(0), 0.0, 65.0, false), 0);
    }
}
