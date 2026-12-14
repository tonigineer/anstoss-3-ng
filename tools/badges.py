#!/usr/bin/env python3
"""Writes the README's progress badge as a shields.io endpoint file in
`.github/badges/`: how many of the original's screens the replica runs.

Counting the screens needs an installed game, which CI does not have, so the
badge is made here and committed with each pull request:

    ANSTOSS3_DIR="/path/to/ANSTOSS 3" python3 -I tools/badges.py
"""

import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / ".github/badges"
# The dialogs of the game's dialog file, deb/MeineDialoge.rch.
ORIGINAL_DIALOGS = 422


def run(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True)


def colour(percent: float) -> str:
    for limit, name in ((25, "red"), (50, "orange"), (75, "yellow"), (90, "green")):
        if percent < limit:
            return name
    return "brightgreen"


def badge(name: str, label: str, message: str, color: str) -> None:
    body = {"schemaVersion": 1, "label": label, "message": message, "color": color}
    (OUT / f"{name}.json").write_text(json.dumps(body) + "\n")
    print(f"{label}: {message}")


def main() -> int:
    if not os.environ.get("ANSTOSS3_DIR"):
        print("ANSTOSS3_DIR must name the installed game: the screens are counted in it",
              file=sys.stderr)
        return 2
    OUT.mkdir(parents=True, exist_ok=True)

    screens = run("cargo", "run", "-q", "--bin", "anstoss-3-1", "--", "--screens")
    if screens.returncode:
        print(screens.stderr, file=sys.stderr)
        return 1
    count = len(screens.stdout.split())
    badge("progress", "progress", f"{count}/{ORIGINAL_DIALOGS} screens",
          colour(100 * count / ORIGINAL_DIALOGS))
    return 0


if __name__ == "__main__":
    sys.exit(main())
