//! How long each screen takes to come up: the work of [`super::open`] for
//! every dialog a screen runs, in both looks, on its first visit and on a
//! visit again, with a hash of the pictures it made, so that a faster open is
//! seen to draw the same.

use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::Instant;

use bevy::ecs::system::System;
use bevy::prelude::*;
use image::RgbaImage;

use a3_screens::host::Host;
use a3_screens::screens::start::START;
use a3_screens::script::{Runner, Script};

use super::backdrop::Backdrops;
use super::classic::ClassicDialog;
use super::remastered::{Root, offers};
use super::{OpenDialog, Underlay, open};
use crate::look::{CANVAS, Look, SharpMaterial};
use crate::{Fonts, Game, Screen};

/// Loads the newest save and stops on its line-up, where the screens open
/// on a running season.
const LOAD: &str = include_str!("../../../a3-screens/scripts/load.txt");

/// The game's folder with `saves` of its own, holding one save of the
/// game's: what the season's walk saves goes there, not among the user's.
/// Each test names its own, since the tests run side by side and each
/// starts by clearing it.
fn farm(dir: &Path, name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("saves")).unwrap();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != "saves" {
            std::os::unix::fs::symlink(entry.path(), root.join(entry.file_name())).unwrap();
        }
    }
    // With its time, which the load and save lists show.
    let (from, to) = (dir.join("saves/A.an3"), root.join("saves/A.an3"));
    std::fs::copy(&from, &to).unwrap();
    let saved = std::fs::metadata(&from).unwrap().modified().unwrap();
    std::fs::File::options().write(true).open(&to).unwrap().set_modified(saved).unwrap();
    root
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

/// The remastered look's wide picture, the first thing on its root.
fn wide_picture(world: &mut World) -> Option<RgbaImage> {
    let roots: Vec<Entity> = world.query_filtered::<Entity, With<Root>>().iter(world).collect();
    let mut nodes = world.query::<(&ImageNode, &Node, &ChildOf)>();
    let wide = nodes.iter(world).find(|(_, node, parent)| {
        roots.contains(&parent.parent()) && node.width == Val::Px(CANVAS.x)
    });
    let handle = wide.map(|(image, _, _)| image.image.clone())?;
    let image = world.resource::<Assets<Image>>().get(&handle)?;
    let size = image.size();
    RgbaImage::from_raw(size.x, size.y, image.data.clone()?)
}

/// The app's world as [`super::open`] finds it on the line-up of the
/// newest save, in the look chosen, and `open` ready to run in it; the
/// game is read through the farm `name`.
fn at_line_up(dir: &Path, name: &str, remastered: bool) -> (World, impl System<In = (), Out = ()>) {
    let mut game = a3_screens::game::Game::load(&farm(dir, name)).unwrap();
    a3_screens::screens::compose(&mut game);
    let (runner, result) = Runner::play(&game, &Script::parse(LOAD).unwrap());
    result.unwrap_or_else(|err| panic!("{err}\n{}", runner.log.join("\n")));
    let host: Host = runner.host;

    let mut world = World::new();
    world.insert_resource(Game(game));
    world.insert_resource(OpenDialog(host));
    world.insert_resource(State::new(Screen::Starting));
    world.init_resource::<NextState<Screen>>();
    world.insert_resource(Fonts { regular: Handle::default(), bold: Handle::default() });
    world.init_resource::<Assets<Image>>();
    world.init_resource::<Assets<SharpMaterial>>();
    world.insert_resource(Look::new(remastered));
    world.init_resource::<Underlay>();
    world.init_resource::<Backdrops>();
    let mut system = IntoSystem::into_system(open);
    system.initialize(&mut world);
    (world, system)
}

struct Opened {
    micros: f64,
    classic: u64,
    wide: Option<u64>,
}

/// Opens dialog `id` as the app enters its screen, and leaves it as the app
/// leaves it; the time the open took and the pictures it made.
fn open_once(
    world: &mut World,
    system: &mut impl System<In = (), Out = ()>,
    id: u16,
) -> Option<Opened> {
    let shown = world.resource_scope::<OpenDialog, _>(|world, mut host| {
        let game = &world.resource::<Game>().0;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| host.0.open_alone(game, id)))
            .unwrap_or(false)
    });
    if !shown {
        eprintln!("{id}: no screen opens it alone");
        return None;
    }
    world.insert_resource(State::new(Screen::Dialog(id)));
    let images_before: Vec<_> = world.resource::<Assets<Image>>().ids().collect();
    let materials_before: Vec<_> = world.resource::<Assets<SharpMaterial>>().ids().collect();
    let start = Instant::now();
    system.run((), world).unwrap();
    let micros = start.elapsed().as_secs_f64() * 1e6;
    if world.get_resource::<ClassicDialog>().is_none_or(|c| c.id() != id) {
        eprintln!("{id}: not drawn");
    }

    let classic = world.get_resource::<ClassicDialog>().filter(|c| c.id() == id);
    let classic = classic.and_then(|c| c.last_frame(world.resource::<Assets<Image>>()));
    let classic = classic.map(|frame| hash(frame.as_raw()));
    let wide = wide_picture(world);
    let wide_hash = wide.as_ref().map(|w| hash(w.as_raw()));
    // What the app's capture of the screen would hold, for a popup over it.
    if world.resource::<Look>().showing_remastered()
        && let Some(picture) = wide
    {
        *world.resource_mut::<Underlay>() = Underlay { from: id, picture: Some(picture) };
    } else {
        *world.resource_mut::<Underlay>() = Underlay::default();
    }
    // Leaving the screen: its entities go, and the pictures of the screen
    // before, which the app lets go of with their handles.
    let stages: Vec<Entity> =
        world.query_filtered::<Entity, With<DespawnOnExit<Screen>>>().iter(world).collect();
    stages.into_iter().for_each(|stage| _ = world.despawn(stage));
    let mut images = world.resource_mut::<Assets<Image>>();
    images_before.into_iter().for_each(|image| _ = images.remove(image));
    let mut materials = world.resource_mut::<Assets<SharpMaterial>>();
    materials_before.into_iter().for_each(|material| _ = materials.remove(material));
    Some(Opened { micros, classic: classic?, wide: wide_hash })
}

/// Every screen's open, timed in both looks: first visits, then visits
/// again. Prints a line a screen — look, visit, dialog, whether it is a
/// popup, whether it has a remastered look, microseconds, the classic
/// frame's hash, the wide picture's — for the release build:
/// `cargo test --release -p a3-app opening_every_screen -- --ignored --nocapture`.
/// `A3_LOOKS` names the looks to time, `classic,remastered` without it.
#[test]
#[ignore = "reads an installed game from $ANSTOSS3_DIR; a measurement, best run alone in release"]
fn opening_every_screen_is_timed_in_both_looks() {
    let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
    let looks = std::env::var("A3_LOOKS").unwrap_or_else(|_| "classic,remastered".to_owned());
    let mut unopened = Vec::new();
    for look in looks.split(',') {
        let (mut world, mut system) = at_line_up(&dir, "a3-open-times", look == "remastered");
        let silent = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        for visit in ["first", "again"] {
            for id in Host::dialogs() {
                let popup =
                    world.resource::<Game>().dialogs.get(&id).is_some_and(|d| d.frame.is_some());
                match open_once(&mut world, &mut system, id) {
                    Some(o) => println!(
                        "open\t{look}\t{visit}\t{id}\t{}\t{}\t{:.1}\t{:016x}\t{}",
                        u8::from(popup),
                        u8::from(offers(id)),
                        o.micros,
                        o.classic,
                        o.wide.map_or("-".to_owned(), |w| format!("{w:016x}")),
                    ),
                    None if visit == "first" => unopened.push((look.to_owned(), id)),
                    None => {}
                }
            }
        }
        std::panic::set_hook(silent);
    }
    eprintln!("not opened alone: {unopened:?}");
}

#[test]
#[ignore = "reads an installed game from $ANSTOSS3_DIR"]
fn a_screen_in_the_classic_look_builds_nothing_of_the_remastered_one() {
    let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
    let (mut world, mut system) = at_line_up(&dir, "a3-open-classic", false);
    assert!(offers(START));
    let opened = world.resource_scope::<OpenDialog, _>(|world, mut host| {
        host.0.open_alone(&world.resource::<Game>().0, START)
    });
    assert!(opened);
    world.insert_resource(State::new(Screen::Dialog(START)));
    system.run((), &mut world).unwrap();

    assert!(world.get_resource::<ClassicDialog>().is_some_and(|c| c.id() == START));
    assert_eq!(world.query_filtered::<(), With<Root>>().iter(&world).count(), 0);
    assert!(world.resource::<Backdrops>().is_empty());
}
