# Anstoss 3.1

<p align="center">
  <a href="#work-in-progress"><img src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/tonigineer/anstoss-3-ng/main/.github/badges/progress.json" alt="Progress"></a>
  <a href="https://github.com/tonigineer/anstoss-3-ng/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/tonigineer/anstoss-3-ng/ci.yml?branch=main&label=CI" alt="CI"></a>
  <a href="https://github.com/tonigineer/anstoss-3-ng/actions/workflows/ci.yml"><img src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/tonigineer/anstoss-3-ng/badges/coverage.json" alt="Coverage"></a>
  <br>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.97.1%2B-orange?logo=rust" alt="Rust 1.97.1+"></a>
  <a href="https://bevyengine.org"><img src="https://img.shields.io/badge/Bevy-0.20-232326" alt="Bevy 0.20"></a>
  <a href="https://tonigineer.github.io/anstoss-3-ng/"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-blue" alt="Platforms: Linux, Windows"></a>
</p>

## Work in progress

> [!NOTE]
> Not playable from start to finish yet: many screens and rules of the
> original are still being rebuilt.

An unofficial, fan-made reimplementation of **ANSTOSS 3 – Der
Fußballmanager** (Ascaron, 2000), in Rust, for Linux and Windows. It aims to
match the original screen for screen; every finished screen is checked
pixel by pixel against the original running under Wine. The classic 640×480
look is the default; a remastered 16:9 look for some screens is still in
development.

## You need the original game

> [!IMPORTANT]
> This repository contains **no files of the game** — graphics, texts,
> sounds and football data are read at runtime from a copy of ANSTOSS 3 that
> **you own and have installed**. ANSTOSS 3 is still sold, DRM-free, on
> [GOG](https://www.gog.com/game/anstoss_3) (German only).

Not affiliated with or endorsed by Ascaron or the current rights holders of
ANSTOSS; "ANSTOSS" is a trademark of its owner.

## Documentation

The [documentation](https://tonigineer.github.io/anstoss-3-ng/) covers which
copy of the game works, where Anstoss 3.1 looks for it, what its info overlay
shows, and how to install it:

- [Introduction](https://tonigineer.github.io/anstoss-3-ng/introduction.html)
- [Installing on Windows](https://tonigineer.github.io/anstoss-3-ng/install-windows.html)
- [Installing on Linux](https://tonigineer.github.io/anstoss-3-ng/install-linux.html)

Its sources are in [`docs/`](docs/src/SUMMARY.md); `mdbook build docs` builds
them into `docs/book/`.

## License

The source code is licensed under the GNU General Public License, version 3
or later; see `LICENSE`. It covers the source only — ANSTOSS 3 and any of
its content belong to their rights holders.
