//! The info overlay in the window's corner, which F9 shows and hides: the
//! frame rate and a graph of its last seconds, the memory the program uses,
//! the screen on show, the build of the original game it reads, and the
//! replica's own version with the rate the pacer holds frames to.
//!
//! Hidden, it costs one entry in a ring of frame times a frame; the texts,
//! the memory reading and the graph are redrawn only while it shows.

use std::collections::VecDeque;
use std::path::Path;

use bevy::prelude::*;
use image::{Rgba, RgbaImage};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use a3_files::exe::Exe;

use crate::look::smooth_image;
use crate::pace::Pace;
use crate::{GameDir, Screen};

/// The texts, the memory and the graph are redrawn this often, in seconds,
/// so that they stay readable. The frame rate shown is the mean of the
/// frames between two redraws.
const REFRESH_SECS: f64 = 0.25;
/// The graph shows this last stretch, in seconds, in columns of a pixel.
const HISTORY_SECS: f64 = 4.0;
const GRAPH_SIZE: (u32, u32) = (240, 60);
/// The top of the graph, as a share of the paced rate: room for frames that
/// come faster than vsync would let them.
const GRAPH_HEADROOM: f64 = 1.25;
const TRACE: Rgba<u8> = Rgba([0x8f, 0xd0, 0xff, 255]);
/// How thick the trace is, in pixels.
const TRACE_WIDTH: u32 = 2;
const PACED_LINE: Rgba<u8> = Rgba([255, 255, 255, 115]);
/// The labels are padded to this many characters, so that the values line
/// up in Bevy's built-in font, which is monospaced.
const LABEL_WIDTH: usize = 9;

pub fn plugin(app: &mut App) {
    app.init_resource::<Shown>()
        .init_resource::<Frames>()
        .add_systems(Startup, spawn)
        .add_systems(Update, (record, toggle, refresh.run_if(showing)).chain());
}

/// The overlay, which screenshots of the screen leave out.
#[derive(Component)]
pub struct Overlay;

/// Whether F9 has shown the overlay; it starts hidden.
#[derive(Resource, Default)]
pub struct Shown(bool);

impl Shown {
    /// The overlay's visibility, unless a screenshot leaves it out.
    pub fn visibility(&self) -> Visibility {
        if self.0 { Visibility::Inherited } else { Visibility::Hidden }
    }
}

#[derive(Component)]
struct FrameRate;

/// The lines under the graph.
#[derive(Component)]
struct Details;

/// The frames of the last few seconds: when each ended and how long it
/// took, in seconds of real time.
#[derive(Resource, Default)]
struct Frames(VecDeque<(f64, f64)>);

/// What the overlay reads besides the frames: the original's build, read
/// once, and the program's own process.
#[derive(Resource)]
struct Info {
    original: String,
    graph: Handle<Image>,
    system: System,
    pid: Option<Pid>,
}

impl Info {
    /// The memory the program uses, in bytes: its resident set on Linux,
    /// its working set on Windows.
    fn memory(&mut self) -> Option<u64> {
        let pid = self.pid?;
        let kind = ProcessRefreshKind::nothing().with_memory();
        self.system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, kind);
        self.system.process(pid).map(|process| process.memory())
    }
}

fn spawn(mut commands: Commands, dir: Res<GameDir>, mut images: ResMut<Assets<Image>>) {
    let (width, height) = GRAPH_SIZE;
    let graph = images.add(smooth_image(RgbaImage::new(width, height)));
    let pid = sysinfo::get_current_pid().inspect_err(|err| warn!("no memory to show: {err}")).ok();
    commands.insert_resource(Info {
        original: original(&dir.0),
        graph: graph.clone(),
        system: System::new(),
        pid,
    });

    let overlay = commands
        .spawn((
            Overlay,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.55)),
            Visibility::Hidden,
            GlobalZIndex(100),
            Pickable::IGNORE,
        ))
        .id();
    let text = |text: &str| {
        (
            Text::new(text),
            TextFont { font_size: FontSize::Px(18.0), ..default() },
            TextColor(Color::WHITE),
            Pickable::IGNORE,
            ChildOf(overlay),
        )
    };
    commands.spawn((FrameRate, text("-- fps")));
    commands.spawn((
        ImageNode::new(graph),
        Node {
            width: Val::Px(width as f32),
            height: Val::Px(height as f32),
            margin: UiRect { top: Val::Px(4.0), bottom: Val::Px(6.0), ..default() },
            ..default()
        },
        Pickable::IGNORE,
        ChildOf(overlay),
    ));
    commands.spawn((Details, text("")));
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

/// Keeps every frame of the graph's stretch, whether the overlay shows or
/// not, so that it comes up with its history. Real time, as virtual time
/// cuts a long frame short.
fn record(time: Res<Time<Real>>, mut frames: ResMut<Frames>) {
    let (now, took) = (time.elapsed_secs_f64(), time.delta_secs_f64());
    if took > 0.0 {
        frames.0.push_back((now, took));
    }
    while frames.0.front().is_some_and(|&(end, _)| end < now - HISTORY_SECS) {
        frames.0.pop_front();
    }
}

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut shown: ResMut<Shown>,
    mut overlay: Query<&mut Visibility, With<Overlay>>,
) {
    if keys.just_pressed(KeyCode::F9) {
        shown.0 = !shown.0;
        overlay.iter_mut().for_each(|mut visibility| *visibility = shown.visibility());
    }
}

fn showing(shown: Res<Shown>) -> bool {
    shown.0
}

#[allow(clippy::too_many_arguments)]
fn refresh(
    time: Res<Time<Real>>,
    shown: Res<Shown>,
    frames: Res<Frames>,
    pace: Res<Pace>,
    screen: Res<State<Screen>>,
    mut info: ResMut<Info>,
    mut images: ResMut<Assets<Image>>,
    mut since: Local<f64>,
    mut rate: Single<&mut Text, (With<FrameRate>, Without<Details>)>,
    mut details: Single<&mut Text, (With<Details>, Without<FrameRate>)>,
) {
    *since += time.delta_secs_f64();
    // Shown again, it is brought up to date at once.
    if *since < REFRESH_SECS && !shown.is_changed() {
        return;
    }
    *since = 0.0;
    let now = time.elapsed_secs_f64();
    rate.0 = frame_rate(frames.0.iter().copied(), now)
        .map_or_else(|| "-- fps".to_owned(), |fps| format!("{fps:.0} fps"));
    let lowest = columns(frames.0.iter().copied(), now, GRAPH_SIZE.0 as usize);
    let graph = draw_graph(&lowest, pace.hz());
    if let Some(mut image) = images.get_mut(&info.graph) {
        image.data = Some(graph.into_raw());
    }
    let mebibytes = 1024 * 1024;
    let memory = info.memory().map_or_else(|| "--".to_owned(), |m| format!("{} MB", m / mebibytes));
    let replica =
        format!("Anstoss 3.1 {}, paced at {} Hz", env!("CARGO_PKG_VERSION"), hertz(pace.hz()));
    let lines = [
        ("memory", memory),
        ("screen", screen_name(*screen.get())),
        ("original", info.original.clone()),
        ("replica", replica),
    ];
    details.0 = lines.map(|(label, value)| format!("{label:<LABEL_WIDTH$}{value}")).join("\n");
}

fn screen_name(screen: Screen) -> String {
    match screen {
        Screen::Intro => "intro".to_owned(),
        Screen::Starting => "starting".to_owned(),
        Screen::Extro => "extro".to_owned(),
        Screen::Dialog(id) => format!("dialog {id}"),
    }
}

/// A rate with the hundredths it has, as "161" or "59.94".
fn hertz(hz: f64) -> String {
    let hundredths = format!("{hz:.2}");
    hundredths.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The frames a second of the frames that ended in the last
/// [`REFRESH_SECS`] before `now`: how many there were over how long they
/// took.
fn frame_rate(frames: impl Iterator<Item = (f64, f64)>, now: f64) -> Option<f64> {
    let recent = frames.filter(|&(end, _)| end > now - REFRESH_SECS);
    let (count, took) = recent.fold((0u32, 0.0), |(count, took), (_, t)| (count + 1, took + t));
    (count > 0).then(|| f64::from(count) / took)
}

/// The lowest frame rate in each of `count` equal columns of the last
/// [`HISTORY_SECS`] before `now`, or `None` where no frame was. A frame
/// counts in every column it lasted into, so that a single slow frame shows
/// however narrow the columns are.
fn columns(frames: impl Iterator<Item = (f64, f64)>, now: f64, count: usize) -> Vec<Option<f64>> {
    let start = now - HISTORY_SECS;
    let width = HISTORY_SECS / count as f64;
    let mut lowest: Vec<Option<f64>> = vec![None; count];
    for (end, took) in frames {
        let rate = 1.0 / took;
        let first = ((end - took - start) / width).floor().max(0.0) as usize;
        let last = (((end - start) / width).ceil().max(0.0) as usize).min(count);
        for column in lowest.iter_mut().take(last).skip(first) {
            *column = Some(column.map_or(rate, |lowest| lowest.min(rate)));
        }
    }
    lowest
}

/// The graph of each column's lowest frame rate, from 0 at the bottom to
/// [`GRAPH_HEADROOM`] times the `paced` rate at the top, each column joined
/// to the next, with a faint line at the paced rate.
fn draw_graph(lowest: &[Option<f64>], paced: f64) -> RgbaImage {
    let (width, height) = GRAPH_SIZE;
    let top = paced * GRAPH_HEADROOM;
    let row = |rate: f64| {
        let below_top = (1.0 - rate / top) * f64::from(height);
        below_top.clamp(0.0, f64::from(height - TRACE_WIDTH)) as u32
    };
    let mut graph = RgbaImage::new(width, height);
    let paced_row = row(paced);
    for x in 0..width {
        graph.put_pixel(x, paced_row, PACED_LINE);
    }
    for (x, rate) in lowest.iter().enumerate().take(width as usize) {
        let Some(rate) = *rate else { continue };
        let here = row(rate);
        let next = lowest.get(x + 1).copied().flatten().map_or(here, row);
        for y in here.min(next)..here.max(next) + TRACE_WIDTH {
            graph.put_pixel(x as u32, y, TRACE);
        }
    }
    graph
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FAST: f64 = 0.00625;
    const SLOW: f64 = 0.4;

    /// An empty folder of its own, which holds no game.
    fn no_game(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("a3-overlay-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn each_column_of_the_graph_keeps_its_slowest_frame() {
        // Frames at 160 fps from 6.502 s on, with one of 400 ms after 8 s.
        let mut frames = Vec::new();
        let mut end = 6.502;
        while end < 8.0 {
            end += FAST;
            frames.push((end, FAST));
        }
        end += SLOW;
        frames.push((end, SLOW));
        while end < 10.0 {
            end += FAST;
            frames.push((end, FAST));
        }
        let lowest = columns(frames.into_iter(), 10.01, 240);

        // Before the first frame the graph is empty; from it on, every
        // column has a frame.
        assert!(lowest[..29].iter().all(Option::is_none));
        assert!(lowest[29..].iter().all(Option::is_some));
        // The slow frame shows in every column it lasted into, and only there.
        let at =
            |fps: f64| move |rate: &Option<f64>| rate.is_some_and(|rate| (rate - fps).abs() < 1e-9);
        assert!(lowest[119..144].iter().all(at(1.0 / SLOW)));
        assert!(lowest[29..119].iter().chain(&lowest[144..]).all(at(1.0 / FAST)));
    }

    #[test]
    fn the_frame_rate_is_the_mean_of_the_last_quarter_second() {
        // A second at 160 fps, then frames of 25 ms from 9.7 s on.
        let mut frames: Vec<(f64, f64)> =
            (1..=160).map(|k| (8.7 + k as f64 * FAST, FAST)).collect();
        frames.extend((1..=12).map(|k| (9.7 + k as f64 * 0.025, 0.025)));
        let rate = frame_rate(frames.into_iter(), 10.01).unwrap();
        assert!((rate - 40.0).abs() < 1e-9, "{rate}");
        assert_eq!(frame_rate(std::iter::empty(), 10.0), None);
    }

    #[test]
    fn a_folder_without_the_game_names_its_unreadable_exe() {
        let dir = no_game("exe");
        assert_eq!(original(&dir), "ANSTOSS 3 (unreadable anstoss3.exe)");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The overlay alone in an app without a window, reading `dir`.
    fn app(dir: &Path) -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time<Real>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Pace>()
            .insert_resource(State::new(Screen::Intro))
            .insert_resource(GameDir(dir.to_owned()))
            .add_plugins(plugin);
        app.update();
        app
    }

    /// A frame in which F9 went down, and up again after it; the input
    /// plugin that would clear it is not in the app.
    fn press_f9(app: &mut App) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F9);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
    }

    fn visibility(app: &mut App) -> Visibility {
        *app.world_mut().query_filtered::<&Visibility, With<Overlay>>().single(app.world()).unwrap()
    }

    fn details(app: &mut App) -> String {
        app.world_mut()
            .query_filtered::<&Text, With<Details>>()
            .single(app.world())
            .unwrap()
            .0
            .clone()
    }

    #[test]
    fn the_overlay_starts_hidden_and_f9_shows_it_and_hides_it() {
        let dir = no_game("toggle");
        let mut app = app(&dir);
        assert_eq!(visibility(&mut app), Visibility::Hidden);
        assert_eq!(details(&mut app), "");

        press_f9(&mut app);
        assert_eq!(visibility(&mut app), Visibility::Inherited);
        // Filled in at once, not a quarter second later.
        let shown = details(&mut app);
        assert!(shown.contains("screen   intro"), "{shown}");
        assert!(shown.contains("original ANSTOSS 3 (unreadable anstoss3.exe)"), "{shown}");

        press_f9(&mut app);
        assert_eq!(visibility(&mut app), Visibility::Hidden);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_texts_are_redrawn_every_quarter_second() {
        let dir = no_game("redraw");
        let mut app = app(&dir);
        press_f9(&mut app);
        let drawn = |app: &mut App| {
            let world = app.world_mut();
            let rate = world.query_filtered::<Entity, With<FrameRate>>().single(world).unwrap();
            world.entity(rate).get_ref::<Text>().unwrap().last_changed()
        };
        // The clock's first update only starts it.
        app.world_mut().resource_mut::<Time<Real>>().update_with_duration(Duration::ZERO);
        let mut last = drawn(&mut app);
        let redrawn: Vec<bool> = (0..6)
            .map(|_| {
                let mut time = app.world_mut().resource_mut::<Time<Real>>();
                time.update_with_duration(Duration::from_millis(100));
                app.update();
                let now = drawn(&mut app);
                std::mem::replace(&mut last, now) != now
            })
            .collect();
        assert_eq!(redrawn, [false, false, true, false, false, true]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
