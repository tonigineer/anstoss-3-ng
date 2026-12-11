#!/bin/bash
# The original's campaign of crates/a3-screens/scripts/campaign.txt, kept
# for the replay of a recorded campaign (crates/a3-screens/src/script.rs,
# `the_recorded_campaign_replays_draw_for_draw`):
#
#   tools/oracle/campaign.sh
#
# Plays the oracle once, from a new game of its own — two human managers
# (seeded 1, A3PROBE_SRAND), each taking the first of his offers — in
# three passes over the same game: to the first line-up (dialog 147),
# where it closes that line-up with the very bar click every later one
# gets and dumps runs/campaign/first-turn.an3 right after; season one
# over its turn to
# the second season's day 7; and season two over its turn to the third
# season's day 7. A dump of every new day goes into one dir per season
# (the day-NNN names repeat), switching the probe's dumps dir between
# the passes; the days the game plays on over a pass gap fall into the
# dir before it. One dump at the end (final.an3). The run's trace of
# random draws goes straight into runs/campaign/draws.bin — the probe
# writes where A3PROBE_TRACE says, so the run sets it there and the
# plain runs/draws.bin is never written — and runs/campaign/offset
# holds where the walk from the line-up starts in it: the main
# generator's draws of range 2 or more before probe.log's first showing
# of the line-up, which is where the replay's `now random` sets the
# generator. The campaign keeps its own runs/campaign/ dir — the season
# run's runs/season/ and the plain runs/draws.bin stay as they are.
# The saves the oracle's copy had are put back at the end.
set -uo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
oracle=${ANSTOSS3_ORACLE:-"$HOME/.cache/anstoss-3.1/oracle"}
out="$oracle/runs/campaign"
script="$here/crates/a3-screens/scripts/campaign.txt"

if [ "${1:-}" = --inside ]; then
    set -e
    probe() { python3 "$here/tools/probe/client.py" "$@"; }
    driver() { "$here/target/debug/anstoss-3-1" --original "$@"; }
    windows() { local path; path=$(realpath "$1"); echo "Z:${path//\//\\}"; }
    base=$(mktemp) p1=$(mktemp) p2=$(mktemp) p3=$(mktemp)
    trap 'rm -f "$base" "$p1" "$p2" "$p3"' EXIT
    grep -v '^until' "$script" > "$base"
    { cat "$base"; echo "until day 9"; } > "$p1"
    { cat "$base"; echo "until season"; echo "until day 14"; } > "$p2"
    { cat "$base"; echo "until season"; echo "until day 14"; } > "$p3"
    mkdir -p "$out/season-1" "$out/season-2"
    rm -f "$out"/*.an3 "$out"/season-*/day-*.an3
    probe "dumps $(windows "$out/season-1")" > /dev/null
    driver "$p1"
    # Every pass ends past the week its stop day falls in, never at a
    # line-up or its 384 question: with each human signing, a week shows
    # one line-up per manager (a pair) and closing one answers its 384
    # with OK (4741), the hub's 1900 end-of-turn check; the match then
    # applies both managers' entries from the six pending line-ups. Stopping
    # at the first line-up and closing (or leaving) it runs that kickoff
    # while the other manager's entry was never registered: FUN_0063a108
    # answers null, FUN_0063c908+0x5b reads null+4, the page fault at
    # 0x63c963 kills thread 016c and the game limps to its death days
    # later (all three earlier attempts, day ~48). Letting the union's
    # own handlers close the pair in-pass and stopping at day 9/14, when
    # the week's kickoffs are through, leaves nothing pending at the pass
    # gap. The dump then finds the generator a week of draws past the
    # line-up's showing (the gate rewinds over them).
    probe "dump $(windows "$out")\\first-turn.an3" > /dev/null
    driver "$p2"
    probe "dumps off" "dumps $(windows "$out/season-2")" > /dev/null
    driver "$p3"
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
# The trace goes to the campaign's own dir; the plain runs/draws.bin,
# which the sim tests read, is left alone (tools/oracle/run.sh).
mkdir -p "$out"
export A3PROBE_TRACE="Z:${out//\//\\}\\draws.bin"
mv -f "$saves"/*.an3 "$aside/" 2> /dev/null
status=75
for _ in 1 2 3; do
    A3PROBE_SRAND=1 "$here/tools/oracle/run.sh" "$here/tools/oracle/campaign.sh" --inside > "$oracle/runs/campaign.log" 2>&1
    status=$?
    # Once more if the game crashed (tools/oracle/run.sh).
    [ $status = 75 ] || break
done
rm -f "$saves"/*.an3
mv -f "$aside"/*.an3 "$saves/" 2> /dev/null
if [ $status != 0 ] || [ ! -f "$out/final.an3" ] || [ ! -f "$out/first-turn.an3" ]; then
    echo "see $oracle/runs/campaign.log" >&2
    exit 1
fi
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
