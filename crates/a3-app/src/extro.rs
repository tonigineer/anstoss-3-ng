//! The extro: `videos/EXTRO.AVI` played with its own soundtrack once
//! "Spiel beenden" has ended the game cycle, as the original's main loop
//! plays it before leaving (`FLOW.md` step 4). The program ends after the
//! last frame; any key but F9, or any mouse button, ends it at once.
//!
//! Indeo 3 frames are delta-coded, so the decoder takes the chunks in stream
//! order and the clock only picks which one to show; a frame is otherwise
//! shown as in [`crate::intro`].

use bevy::prelude::*;
use image::RgbaImage;

use a3_files::avi::Avi;
use a3_files::iv32::Iv32;

use crate::look::{
    AMBIENT_TINT, CANVAS, CLASSIC, SharpMaterial, VideoFrame, canvas_rect, classic_rect,
    show_frame as show, smooth_image, spawn_classic_layer, spawn_stage,
};
use crate::{GameDir, Screen};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Extro), start)
        .add_systems(Update, (show_frame, quit_on_key).run_if(in_state(Screen::Extro)))
        .add_systems(OnExit(Screen::Extro), |mut commands: Commands| {
            commands.remove_resource::<Extro>();
        });
}

#[derive(Resource)]
struct Extro {
    video: Avi,
    /// IV32 keeps the picture standing over empty chunks, so it is fed the
    /// frames in order; `fed` counts the chunks it has taken.
    decoder: Iv32,
    fed: usize,
    classic: Handle<Image>,
    material: Handle<SharpMaterial>,
    remastered: Handle<Image>,
    ambient: Handle<Image>,
    shown: usize,
    /// Fallback clock for when there is no audio device to follow.
    elapsed: f64,
}

#[derive(Component)]
struct Soundtrack;

fn start(
    mut commands: Commands,
    dir: Res<GameDir>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SharpMaterial>>,
    mut sounds: ResMut<Assets<AudioSource>>,
    mut exit: MessageWriter<AppExit>,
) {
    let path = dir.0.join("videos/EXTRO.AVI");
    let opened = Avi::open(&path).and_then(|video| {
        let mut decoder = Iv32::new();
        let mut fed = 0;
        let first = decode(&video, &mut decoder, &mut fed, 0)?;
        Ok((video, decoder, fed, first))
    });
    let (video, decoder, fed, first) = match opened {
        Ok(opened) => opened,
        Err(err) => {
            warn!("{}: {err}; leaving without the extro", path.display());
            exit.write(AppExit::Success);
            return;
        }
    };

    let frame = VideoFrame::new(first);
    let (classic, remastered, ambient) = (
        images.add(smooth_image(frame.classic)),
        images.add(smooth_image(frame.remastered)),
        images.add(smooth_image(frame.ambient)),
    );
    let stage = spawn_stage(&mut commands, Screen::Extro);
    commands.spawn((
        ImageNode::new(ambient.clone()).with_color(AMBIENT_TINT),
        canvas_rect(0.0, 0.0, CANVAS.x, CANVAS.y),
        ChildOf(stage),
    ));
    commands.spawn((
        ImageNode::new(remastered.clone()),
        classic_rect(0.0, 0.0, CLASSIC.x, CLASSIC.y),
        ChildOf(stage),
    ));
    let material = spawn_classic_layer(&mut commands, stage, &mut materials, classic.clone());

    if let Some(wav) = video.sound_wav() {
        let soundtrack = sounds.add(AudioSource { bytes: wav.into() });
        commands.spawn((
            Soundtrack,
            AudioPlayer::new(soundtrack),
            PlaybackSettings::ONCE,
            DespawnOnExit(Screen::Extro),
        ));
    }
    commands.insert_resource(Extro {
        video,
        decoder,
        fed,
        classic,
        material,
        remastered,
        ambient,
        shown: 0,
        elapsed: 0.0,
    });
}

/// Shows the frame matching the soundtrack's position, so picture and sound
/// cannot drift apart, and ends the program after the last one.
fn show_frame(
    time: Res<Time>,
    mut extro: ResMut<Extro>,
    sink: Option<Single<&AudioSink, With<Soundtrack>>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SharpMaterial>>,
    mut exit: MessageWriter<AppExit>,
) {
    extro.elapsed += time.delta_secs_f64();
    let clock = sink.map_or(extro.elapsed, |sink| sink.position().as_secs_f64());
    let Some(frame) = frame_at(clock, extro.video.frame_secs(), extro.video.frame_count()) else {
        exit.write(AppExit::Success);
        return;
    };
    if frame == extro.shown {
        return;
    }
    extro.shown = frame;

    let Extro { video, decoder, fed, .. } = &mut *extro;
    let pixels = match decode(video, decoder, fed, frame) {
        Ok(pixels) => pixels,
        Err(err) => return warn!("extro frame {frame}: {err}"),
    };
    let VideoFrame { classic, remastered, ambient } = VideoFrame::new(pixels);
    show(&mut images, &mut materials, &extro.classic, &extro.material, classic);
    for (handle, frame) in [(&extro.remastered, remastered), (&extro.ambient, ambient)] {
        if let Some(mut image) = images.get_mut(handle) {
            image.data = Some(frame.into_raw());
        }
    }
}

/// The frame to show at this second of the soundtrack, or `None` once the
/// last one has passed and the program ends with it: 600 frames at 7.5 fps
/// make the 80 seconds the extro runs.
fn frame_at(clock: f64, frame_secs: f64, count: usize) -> Option<usize> {
    let frame = (clock / frame_secs) as usize;
    (frame < count).then_some(frame)
}

/// Frame `frame`'s pixels: every chunk up to it is fed first, since a frame
/// may only be a difference from the one before.
fn decode(
    video: &Avi,
    decoder: &mut Iv32,
    fed: &mut usize,
    frame: usize,
) -> std::io::Result<RgbaImage> {
    while *fed <= frame {
        decoder.decode(video.frame(*fed))?;
        *fed += 1;
    }
    let rgba: Vec<u8> =
        decoder.rgb().chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    RgbaImage::from_raw(video.width, video.height, rgba)
        .ok_or_else(|| std::io::Error::other(format!("frame is not {}×{}", video.width, video.height)))
}

/// Any key but F9, or any mouse button, ends the game: there is nothing
/// after the extro to skip on to.
fn quit_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut exit: MessageWriter<AppExit>,
) {
    let key = keys.get_just_pressed().any(|&key| key != KeyCode::F9);
    if key || mouse.get_just_pressed().next().is_some() {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extro_ends_after_its_80_seconds() {
        let frame_secs = 1.0 / 7.5;
        assert_eq!(frame_at(0.0, frame_secs, 600), Some(0));
        assert_eq!(frame_at(79.99, frame_secs, 600), Some(599));
        assert_eq!(frame_at(80.0, frame_secs, 600), None);
    }
}
