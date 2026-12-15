#!/bin/bash
# The original's walk over the season's turn with save A's dismissed
# manager, for the dialogs he sees there (see the head of
# tools/oracle/scripts/turn364.txt):
#
#   tools/oracle/turn364.sh
#
# Loads the recorded season's own day-364 dump (runs/season/day-364.an3,
# the state after the walk's dismissal behind dialog 49) as the run's only
# save and plays the turn and the jobless season behind it. The run's
# probe.log and draw trace are kept under runs/turn364/, the dumps the
# walk writes go there too; the season's recording under runs/season/ is
# only ever read. The saves the oracle's copy had are put back at the end.
set -uo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
oracle=${ANSTOSS3_ORACLE:-"$HOME/.cache/anstoss-3.1/oracle"}
out="$oracle/runs/turn364"
script="$here/tools/oracle/scripts/turn364.txt"

if [ "${1:-}" = --inside ]; then
    set -e
    probe() { python3 "$here/tools/probe/client.py" "$@"; }
    driver() { timeout 900 "$here/target/debug/anstoss-3-1" --original "$@"; }
    windows() { local path; path=$(realpath "$1"); echo "Z:${path//\//\\}"; }
    mkdir -p "$out"
    rm -f "$out"/*.an3
    probe "dumps $(windows "$out")" > /dev/null
    status=0
    driver "$script" || status=$?
    probe "dumps off" "dump $(windows "$out")\\final.an3" > /dev/null || true
    exit "$status"
fi

saves="$oracle/game/saves"
aside="$oracle/saves-aside"
# One run at a time: the oracle has one saves dir, one display, one port.
exec 9> "$oracle/oracle.lock"
flock 9
(cd "$here" && cargo build -q -p a3-app) || exit 1
mkdir -p "$aside" "$oracle/runs"
mv -f "$saves"/*.an3 "$aside/" 2> /dev/null
cp "$oracle/runs/season/day-364.an3" "$saves/T364.an3"
status=75
for _ in 1 2 3; do
    A3PROBE_SRAND=1 "$here/tools/oracle/run.sh" "$here/tools/oracle/turn364.sh" --inside > "$oracle/runs/turn364.log" 2>&1
    status=$?
    # Once more if the game crashed (tools/oracle/run.sh).
    [ $status = 75 ] || break
done
rm -f "$saves"/*.an3
mv -f "$aside"/*.an3 "$saves/" 2> /dev/null
cp -f "$oracle/runs/probe.log" "$out/probe.log" 2> /dev/null
cp -f "$oracle/runs/draws.bin" "$out/draws.bin" 2> /dev/null
if [ $status != 0 ]; then
    echo "see $oracle/runs/turn364.log" >&2
    exit 1
fi
echo "$out/probe.log"
