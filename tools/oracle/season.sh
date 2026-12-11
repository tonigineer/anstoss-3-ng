#!/bin/bash
# The original's season of tools/oracle/scripts/season.txt, kept for the
# replay of a recorded season (crates/a3-screens/src/script.rs,
# `a_recorded_season_replays_with_its_events`):
#
#   tools/oracle/season.sh
#
# Plays the oracle once, from the save A of saves-kept — the only save in
# its list, so the script's row 0 finds it — with rand() seeded 1
# (A3PROBE_SRAND): the load and the walk up to the first line-up (dialog
# 147), where it dumps runs/season/first-turn.an3, then week after week to
# the season's last day 364 and into its turn, until the day counter has
# turned to the new season (`until season`): it turns behind the nations'
# offers (dialog 356), where the walk stops, while the game's own thread
# draws on past them to the season's overviews (dialog 420) and waits
# there. A dump of every new day (day-NNN.an3) and one at the end
# (final.an3). The run's trace of random draws (draws.bin,
# tools/probe/draws.py) is kept beside them, and runs/season/offset holds
# where the season's own draws start in it: the main generator's draws of
# range 2 or more before probe.log's first showing of the line-up, which
# is where the replay's `now random` sets the generator. The saves the
# oracle's copy had are put back at the end.
set -uo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
oracle=${ANSTOSS3_ORACLE:-"$HOME/.cache/anstoss-3.1/oracle"}
out="$oracle/runs/season"
script="$here/tools/oracle/scripts/season.txt"

if [ "${1:-}" = --inside ]; then
    set -e
    probe() { python3 "$here/tools/probe/client.py" "$@"; }
    driver() { "$here/target/debug/anstoss-3-1" --original "$@"; }
    windows() { local path; path=$(realpath "$1"); echo "Z:${path//\//\\}"; }
    first=$(mktemp) rest=$(mktemp)
    trap 'rm -f "$first" "$rest"' EXIT
    { grep -v '^until' "$script"; echo "until dialog 147"; } > "$first"
    { grep -v '^until' "$script"; echo "until season"; } > "$rest"
    mkdir -p "$out"
    rm -f "$out"/*.an3
    probe "dumps $(windows "$out")" > /dev/null
    driver "$first"
    # The loaded game opens the day's line-up and plays on behind it. The
    # walk stops at that line-up without ever acting on it, and its window
    # then sits in the listing all season (the driver never takes it for
    # the top one) until it swallows the walk at a later line-up. Close it
    # here, as a player would, before anything else comes up: its OK is
    # the centre the dialog file gives id 1 (614 464); it costs no draws.
    probe "click 614 464" > /dev/null
    probe "dump $(windows "$out")\\first-turn.an3" > /dev/null
    driver "$rest"
    probe "dumps off" "dump $(windows "$out")\\final.an3" > /dev/null
    exit 0
fi

saves="$oracle/game/saves"
aside="$oracle/saves-aside"
# One run at a time: the oracle has one saves dir, one display, one port.
exec 9> "$oracle/oracle.lock"
flock 9
(cd "$here" && cargo build -q -p a3-app) || exit 1
mkdir -p "$aside" "$oracle/runs"
mv -f "$saves"/*.an3 "$aside/" 2> /dev/null
cp "$oracle/saves-kept/A.an3" "$saves/"
status=75
for _ in 1 2 3; do
    A3PROBE_SRAND=1 "$here/tools/oracle/run.sh" "$here/tools/oracle/season.sh" --inside > "$oracle/runs/season.log" 2>&1
    status=$?
    # Once more if the game crashed (tools/oracle/run.sh).
    [ $status = 75 ] || break
done
rm -f "$saves"/*.an3
mv -f "$aside"/*.an3 "$saves/" 2> /dev/null
if [ $status != 0 ] || [ ! -f "$out/final.an3" ] || [ ! -f "$out/first-turn.an3" ]; then
    echo "see $oracle/runs/season.log" >&2
    exit 1
fi
cp -f "$oracle/runs/draws.bin" "$out/draws.bin"
python3 -I - "$oracle/runs/probe.log" "$out/draws.bin" "$out/offset" <<'EOF' || exit 1
import re, struct, sys
log, trace, off = sys.argv[1:4]
shown = None
for line in open(log, encoding="utf-8", errors="replace"):
    m = re.search(r"event show dialog=147\b.*\bdraws=(\d+)", line)
    if m:
        shown = int(m.group(1))
        break
if shown is None:
    sys.exit(f"{log}: no showing of dialog 147")
data = open(trace, "rb").read()
record = struct.Struct("<IIiBBH8I")
if len(data) % record.size:
    sys.exit(f"{trace}: {len(data)} bytes, not whole records")
if shown > len(data) // record.size:
    sys.exit(f"{log}: {shown} draws logged, {len(data) // record.size} traced")
print(sum(1 for i in range(shown)
          if (d := record.unpack_from(data, i * record.size))[3] == 0 and d[1] >= 2),
      file=open(off, "w"))
EOF
echo "$out/first-turn.an3"
