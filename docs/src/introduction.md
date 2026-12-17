# Introduction

Anstoss 3.1 is an unofficial, fan-made reimplementation of **ANSTOSS 3 – Der
Fußballmanager** (Ascaron, 2000), written in Rust, for Windows and Linux. It
aims to match the original screen for screen: every finished screen is
checked pixel by pixel against the original running under Wine.

> [!NOTE]
> Anstoss 3.1 is a work in progress. It can't yet be played from start to
> finish, because many of the original's screens and rules are still being
> rebuilt.

The classic 640×480 look is the default. On the screens that have one, F9
switches to a remastered 16:9 look and back.

## You need the original game

Anstoss 3.1 contains **no files of the game**. It reads the graphics, texts,
sounds and football data at runtime from a copy of ANSTOSS 3 that you own and
have installed. ANSTOSS 3 is still sold, DRM-free, on
[GOG](https://www.gog.com/game/anstoss_3), in German only.

Anstoss 3.1 is not affiliated with or endorsed by Ascaron or the current
rights holders of ANSTOSS. "ANSTOSS" is a trademark of its owner.

### Which copy works

Anstoss 3.1 is developed against the **GOG version**. Its `anstoss3.exe` is
the final patched build, file version 1.1.0.0. Some of the game's rules are
tables inside that executable, and Anstoss 3.1 reads them at that build's
addresses, so it would misread an unpatched CD version. It reads any build it
is given, and names the one it found in the window's corner (see below).

- It needs the **installed game folder**, and writes into it. An ISO image or
  the CD alone isn't enough.
- The CD edition of 2003 from Computer Bild Spiele has the same build and
  works as well. It lacks the extro video of the GOG version, so the game
  ends without it. Other CD installations brought up to the final patch may
  work, but are untested.
- Season data updates, which bring new squads in `Data.a3`, load as well.

The top-left corner of the window names the build Anstoss 3.1 found, beside
the frame rate, for example `ANSTOSS 3 Version 1.40 (GOG, 2003-07-02)`.
`unknown build` there means a build it hasn't been checked against.

## The game folder

Anstoss 3.1 looks for the folder that holds `anstoss3.exe` in these places,
and the first one wins:

1. the first command-line argument, as in `anstoss-3-1 "/path/to/ANSTOSS 3"`;
2. the environment variable `ANSTOSS3_DIR`;
3. the folder Anstoss 3.1's own program file is in, if it holds `anstoss3.exe`;
4. the folder GOG installs the game to: `C:\GOG Games\ANSTOSS 3` on Windows,
   and on Linux
   `~/.local/share/bottles/bottles/ANSTOSS-3/drive_c/GOG Games/ANSTOSS 3`.

If none of them holds `anstoss3.exe`, Anstoss 3.1 prints
`No ANSTOSS 3 installation found at …` and exits.

The folder must be **writable**. Like the original, Anstoss 3.1 keeps its
settings, high scores and savegames in the game's own files there:

| File | What it holds | When Anstoss 3.1 writes it |
| --- | --- | --- |
| `musik.cfg` | music and sound effects, set under *Optionen* | when you quit |
| `Konfig3D.cfg` | the 3D options, set under *Optionen* | when you quit |
| `zeit.saq` | the play time | when you quit |
| `Highscore/high00` to `high09` | the high score lists | when you quit |
| `saves/*.an3` | the savegames | when you save under *Spielstand speichern* |
| `alltimes.saq` | the all-time records | never; it is only read |

## Installation

- [Installing on Windows](install-windows.md)
- [Installing on Linux](install-linux.md)

## How it is made

[Ghidra](https://ghidra-sre.org) decompiles `anstoss3.exe`, and
[Claude](https://www.anthropic.com/claude) reads that decompile, writes the
code, and compares every finished screen against the original.

## Licence

The source code is licensed under the GNU General Public License, version 3
or later; see
[`LICENSE`](https://github.com/tonigineer/anstoss-3-ng/blob/main/LICENSE). It
covers the source only. ANSTOSS 3 and all of its content belong to their
rights holders.
