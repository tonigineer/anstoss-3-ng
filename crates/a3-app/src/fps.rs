//! The overlay in the window's corner: the frame rate the application is
//! rendering at, and the build of the original game it reads.

use std::path::Path;

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;

use a3_files::exe::Exe;

use crate::GameDir;

const REFRESH_SECS: f32 = 0.25;

pub fn plugin(app: &mut App) {
    app.add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_systems(Startup, spawn)
        .add_systems(Update, update);
}

/// The overlay, which screenshots of the screen leave out.
#[derive(Component)]
pub struct Overlay;

#[derive(Component)]
struct FrameRate;

fn spawn(mut commands: Commands, dir: Res<GameDir>) {
    let overlay = commands
        .spawn((
            Overlay,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(8.0),
                column_gap: Val::Px(8.0),
                ..default()
            },
            GlobalZIndex(100),
            Pickable::IGNORE,
        ))
        .id();
    let label = |text: String| {
        (
            Text::new(text),
            TextFont { font_size: FontSize::Px(18.0), ..default() },
            TextColor(Color::WHITE),
            BackgroundColor(Color::BLACK.with_alpha(0.55)),
            Node {
                padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            Pickable::IGNORE,
            ChildOf(overlay),
        )
    };
    commands.spawn((FrameRate, label("-- fps".to_owned())));
    commands.spawn(label(original(&dir.0)));
}

/// The original's version and build, as in "ANSTOSS 3 Version 1.40 (GOG,
/// 2003-07-02)", the date being when it was linked. The replica reads some of
/// the game's tables at the GOG build's addresses, so another build is worth
/// seeing at a glance. Bevy's built-in font has ASCII only.
fn original(dir: &Path) -> String {
    let Ok(exe) = Exe::open(&dir.join("anstoss3.exe")) else {
        return "ANSTOSS 3 (unreadable anstoss3.exe)".to_owned();
    };
    let version = exe.version().map(|version| format!(" Version {version}")).unwrap_or_default();
    let mut build = vec![exe.edition().unwrap_or("unknown build").to_owned()];
    build.extend(
        chrono::DateTime::from_timestamp(i64::from(exe.linked()), 0)
            .map(|linked| linked.format("%Y-%m-%d").to_string()),
    );
    format!("ANSTOSS 3{version} ({})", build.join(", "))
}

/// Shows the smoothed frame rate, a few times a second so it stays readable.
fn update(
    time: Res<Time>,
    diagnostics: Res<DiagnosticsStore>,
    mut since: Local<f32>,
    mut text: Single<&mut Text, With<FrameRate>>,
) {
    *since += time.delta_secs();
    if *since < REFRESH_SECS {
        return;
    }
    *since = 0.0;
    if let Some(fps) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed())
    {
        text.0 = format!("{fps:.0} fps");
    }
}
