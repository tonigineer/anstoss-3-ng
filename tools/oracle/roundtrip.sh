#!/bin/bash
# The round trip of the replica's saves through the original, for
# crates/a3-screens/src/script.rs' `the_replica_saves_play_on_in_the_original`:
#
#   tools/oracle/roundtrip.sh
#
# First the replica writes its saves of save A's season
# (`the_replica_writes_saves_for_the_round_trip`, under
# runs/roundtrip/replica, with the manifest naming every point and the
# day its week ends on), each written at a week's line-up, where a
# player's save dialog is. A new game's save stays out: the original
# loads it but dies during day 46 after it.
# The manifest holds only points whose manager still sees a line-up:
# save A's manager is dismissed around day 288, and
# without a club the new season asks him for nothing, so the season's
# turn has no point to stop at until the turn's job offers are built.
# Then the oracle plays each one: its saves hold
# only that save, the script of scripts/season.txt loads it (row 0),
# walks to the save's first line-up (dialog 147) — where rand() sits at 1
# (A3PROBE_SRAND) and the dump first-turn.an3 catches the generator the
# replay sets its own to — closes it, and walks the week to the
# manifest's day (`until day`), dumping final.an3 there. The run's trace
# (draws.bin) and the offset of the line-up inside it (offset, as in
# season.sh) go beside the dumps, one directory per point. A point that
# crashes ends with its own failure; the other points still run, and the
# saves the oracle's copy had are put back at the end.
set -uo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
oracle=${ANSTOSS3_ORACLE:-"$HOME/.cache/anstoss-3.1/oracle"}
root="$oracle/runs/roundtrip"
script="$here/tools/oracle/scripts/season.txt"

if [ "${1:-}" = --inside ]; then
    set -e
    name=$2 target=$3
    out="$root/$name"
    probe() { python3 "$here/tools/probe/client.py" "$@"; }
    driver() { "$here/target/debug/anstoss-3-1" --original "$@"; }
    windows() { local path; path=$(realpath "$1"); echo "Z:${path//\//\\}"; }
    first=$(mktemp) rest=$(mktemp)
    trap 'rm -f "$first" "$rest"' EXIT
    { grep -v '^until' "$script"; echo "until dialog 147"; } > "$first"
    { grep -v '^until' "$script"; echo "until day $target"; } > "$rest"
    mkdir -p "$out"
    rm -f "$out"/*.an3
    probe "dumps $(windows "$out")" > /dev/null
    driver "$first"
    # The line-up of the loaded game, closed as in season.sh: its OK costs
    # no draws, and the dump behind it holds the generator at that moment.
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

# The replica's side first: its saves, each with the generator of its
# moment, and the manifest of the points.
ANSTOSS3_DIR="$oracle/game" ANSTOSS3_ORACLE="$oracle" \
    cargo test -q -p a3-screens --lib the_replica_writes_saves_for_the_round_trip -- --ignored \
    > "$oracle/runs/roundtrip-writer.log" 2>&1 || {
    echo "the replica wrote no saves; see $oracle/runs/roundtrip-writer.log" >&2
    exit 1
}
[ -f "$root/manifest" ] || { echo "no $root/manifest" >&2; exit 1; }

failed=""
while read -r name target; do
    [ -n "$name" ] || continue
    mv -f "$saves"/*.an3 "$aside/" 2> /dev/null
    cp "$root/replica/$name.an3" "$saves/"
    status=75
    for _ in 1 2 3; do
        A3PROBE_SRAND=1 "$here/tools/oracle/run.sh" \
            "$here/tools/oracle/roundtrip.sh" --inside "$name" "$target" \
            > "$oracle/runs/roundtrip-$name.log" 2>&1
        status=$?
        # Once more if the game crashed (tools/oracle/run.sh).
        [ $status = 75 ] || break
    done
    rm -f "$saves"/*.an3
    mv -f "$aside"/*.an3 "$saves/" 2> /dev/null
    if [ $status != 0 ] || [ ! -f "$root/$name/final.an3" ] || [ ! -f "$root/$name/first-turn.an3" ]; then
        echo "$name: see $oracle/runs/roundtrip-$name.log" >&2
        failed=1
        continue
    fi
    cp -f "$oracle/runs/draws.bin" "$root/$name/draws.bin"
    python3 -I - "$oracle/runs/probe.log" "$root/$name/draws.bin" "$root/$name/offset" <<'EOF' || failed=1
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
done < "$root/manifest"
exit ${failed:-0}
