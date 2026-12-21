#!/usr/bin/env bash
# Times the CLI (release build) on every example: sim iterations/s, then weights (EP) and rotation search in seconds.
# Run from the repo root: scripts/bench.sh [examples/foo.json ...]. Times include process start and data load.
set -eu
cargo build --release -p forever-engine -q
bin=target/release/forever-sim
now() { date +%s.%N; }
printf '%-34s %6s %9s %10s %8s %8s\n' example iters sim_s iters/s ep_s rot_s
[ $# -gt 0 ] || set -- examples/*.json
for f in "$@"; do
  [ -e "$f" ] || continue
  n=$(grep -o '"iterations": *[0-9]*' "$f" | grep -o '[0-9]*$' || echo 1)
  t=$(now); $bin sim "$f" >/dev/null 2>&1 || continue; s=$(echo "$(now) - $t" | bc -l)
  t=$(now); $bin weights "$f" >/dev/null 2>&1 || true; w=$(echo "$(now) - $t" | bc -l)
  t=$(now); $bin rotation "$f" >/dev/null 2>&1 || true; r=$(echo "$(now) - $t" | bc -l)
  printf '%-34s %6s %9.3f %10.0f %8.2f %8.2f\n' "$(basename "$f" .json)" "$n" "$s" "$(echo "$n / $s" | bc -l)" "$w" "$r"
done
