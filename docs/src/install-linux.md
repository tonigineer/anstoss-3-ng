# Installing on Linux

Anstoss 3.1 runs natively on 64-bit Linux. GOG sells ANSTOSS 3 only as a
Windows installer, so you use Wine once to unpack the game's files. Anstoss
3.1 reads those files directly, and the game itself never has to run under
Wine.

## 1. Install ANSTOSS 3

Buy ANSTOSS 3 on [GOG](https://www.gog.com/game/anstoss_3), download its
Windows installer, and run it in one of these ways:

- **With [Bottles](https://usebottles.com/):** create a bottle named
  `ANSTOSS-3`, run the installer in it, and keep the installer's suggested
  folder. Anstoss 3.1 then finds the game by itself, at
  `~/.local/share/bottles/bottles/ANSTOSS-3/drive_c/GOG Games/ANSTOSS 3`.
- **With plain Wine:** run the installer with `wine`, and keep its suggested
  folder. In Wine's default prefix, the game lands in
  `~/.wine/drive_c/GOG Games/ANSTOSS 3`.
- **With [innoextract](https://constexpr.org/innoextract/):** it may unpack
  the installer without Wine. This is untested.

Wherever the game ends up, the folder must be writable, because Anstoss 3.1
writes its settings and savegames into it. See
[The game folder](introduction.md#the-game-folder).

## 2. Get Anstoss 3.1

### From a release

> [!NOTE]
> No release has been published yet. Until the first one is, build
> Anstoss 3.1 from source, as the next section describes.

1. Download `anstoss-3.1-<version>-linux-x86_64.tar.gz` from the
   [releases page](https://github.com/tonigineer/anstoss-3-ng/releases).
2. Unpack it:

   ```sh
   tar xzf anstoss-3.1-<version>-linux-x86_64.tar.gz
   ```

   The folder it makes holds `anstoss-3-1`, `README.md` and `LICENSE`.
3. Install the system libraries Anstoss 3.1 needs at runtime:
   - the ALSA library, `libasound.so.2`;
   - udev's library, `libudev.so.1`;
   - the Wayland client library, `libwayland-client.so.0`;
   - for an X11 session, `libX11` and `libxkbcommon`.

   Most desktop installations have them already. On Arch Linux, they come
   with:

   ```sh
   sudo pacman -S --needed alsa-lib systemd-libs wayland libx11 libxkbcommon
   ```

### From source

Anstoss 3.1 needs Rust 1.97.1 or newer, which Bevy 0.20 requires.
Distribution packages of Rust are often older, so install it with
[rustup](https://rustup.rs).

On **Arch Linux**:

```sh
sudo pacman -S --needed base-devel git rustup pkgconf alsa-lib systemd-libs \
    libxkbcommon wayland libx11
rustup default stable
git clone https://github.com/tonigineer/anstoss-3-ng.git && cd anstoss-3-ng
cargo build --release -p a3-app
```

On **Debian and Ubuntu**:

```sh
sudo apt-get install build-essential git curl pkg-config \
    libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libx11-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
git clone https://github.com/tonigineer/anstoss-3-ng.git && cd anstoss-3-ng
cargo build --release -p a3-app
```

The program lands at `target/release/anstoss-3-1`. Run `rustc --version`
to check that your Rust is new enough, and `rustup update stable` to bring
it up to date.

## 3. Start it

Do one of these:

- Pass the game folder as the first argument:

  ```sh
  ./anstoss-3-1 "$HOME/.wine/drive_c/GOG Games/ANSTOSS 3"
  ```

- Set the environment variable `ANSTOSS3_DIR` to the game folder.
- Copy `anstoss-3-1` into the game folder, next to `anstoss3.exe`, and start
  it there.
- With the game in the Bottles folder above, start `anstoss-3-1` with no
  argument.

[The game folder](introduction.md#the-game-folder) lists every place
Anstoss 3.1 looks, in order.

## If it doesn't start

- **`No ANSTOSS 3 installation found at …`:** the folder Anstoss 3.1 tried
  has no `anstoss3.exe`. Pass the folder that holds it as the first
  argument.
- **`error while loading shared libraries`:** a system library from step 2
  is missing. Install the package that holds the library the message names.
