# Installing on Windows

Anstoss 3.1 runs on 64-bit Windows. You install the original game first,
then add Anstoss 3.1 from a release or build it from source.

## 1. Install ANSTOSS 3

1. Buy ANSTOSS 3 on [GOG](https://www.gog.com/game/anstoss_3), and download
   its installer.
2. Run the installer, and keep its suggested folder,
   `C:\GOG Games\ANSTOSS 3`. Anstoss 3.1 finds the game there by itself.
3. If you install somewhere else, pick a folder you can write to without
   administrator rights, and stay out of `C:\Program Files`. Anstoss 3.1
   writes its settings and savegames into the game folder; see
   [The game folder](introduction.md#the-game-folder).

## 2. Get Anstoss 3.1

### From a release

> [!NOTE]
> No release has been published yet. Until the first one is, build
> Anstoss 3.1 from source, as the next section describes.

1. Download `anstoss-3.1-<version>-windows-x86_64.zip` from the
   [releases page](https://github.com/tonigineer/anstoss-3-ng/releases).
2. Unpack it. It holds `anstoss-3-1.exe`, `README.md` and `LICENSE`.

### From source

1. Install [Git for Windows](https://git-scm.com/downloads/win).
2. Install Rust with `rustup-init.exe` from [rustup.rs](https://rustup.rs).
   Rust on Windows needs the Visual Studio C++ build tools, and the installer
   offers to install them. The
   [rustup documentation](https://rust-lang.github.io/rustup/installation/windows-msvc.html)
   covers this step in detail.
3. Anstoss 3.1 needs Rust 1.97.1 or newer, which Bevy 0.20 requires. In a new
   PowerShell window, bring Rust up to date and check its version:

   ```powershell
   rustup update stable
   rustc --version
   ```

4. Clone the repository and build Anstoss 3.1:

   ```powershell
   git clone https://github.com/tonigineer/anstoss-3-ng.git
   cd anstoss-3-ng
   cargo build --release -p a3-app
   ```

   The program lands at `target\release\anstoss-3-1.exe`.

## 3. Start it

Do one of these:

- Copy `anstoss-3-1.exe` into the game folder, next to `anstoss3.exe`, and
  double-click it there.
- With the game in `C:\GOG Games\ANSTOSS 3`, start `anstoss-3-1.exe` from
  wherever it is.
- Pass the game folder as the first argument, from PowerShell:

  ```powershell
  .\anstoss-3-1.exe "D:\Games\ANSTOSS 3"
  ```

[The game folder](introduction.md#the-game-folder) lists every place
Anstoss 3.1 looks, in order, including the environment variable
`ANSTOSS3_DIR`.

## If it doesn't start

- **A console window opens and closes again.** Anstoss 3.1 prints its
  messages in a console window beside its own. If it found no game, it
  prints `No ANSTOSS 3 installation found at …` and exits, which closes the
  console. Start it from PowerShell instead, to read the message.
- **Windows reports that `VCRUNTIME140.dll` was not found.** Anstoss 3.1
  needs Microsoft's Visual C++ runtime. Install the latest x64
  [Visual C++ Redistributable](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist)
  and start it again.
