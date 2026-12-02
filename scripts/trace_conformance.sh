#!/bin/sh
# The Python-vs-Rust conformance gate (docs/conformance.md).
#
# Runs the Python `grue-test` and the Rust `grue-test` over the same test
# files, from the repository root, each writing its golden per-step trace, and
# requires the two trace directories to be identical (`diff -r`): the same
# outcomes, results, output, effects and state digest at every step of every
# test. A difference is a bug in one implementation; it is never filtered here.
#
# Two groups run:
#   games/                          every game's tests; all must pass in both
#   crates/grue-test/tests/fixtures/   a world of edge cases (failing assertions,
#                                   usage errors, rollback, ...). Most of its
#                                   tests fail on purpose, so here the two
#                                   implementations must agree on the exit
#                                   status and on every printed line instead.
#
#   scripts/trace_conformance.sh              # both groups
#   scripts/trace_conformance.sh games/zork1  # one strict group of your own
#
# Environment: TRACE_KEEP=1 keeps the trace directories (printed on exit).
set -eu
cd "$(dirname "$0")/.."

work=$(mktemp -d "${TMPDIR:-/tmp}/grue-trace.XXXXXX")
if [ "${TRACE_KEEP:-}" = 1 ]; then
    trap 'echo "traces kept in $work"' EXIT
else
    trap 'rm -rf "$work"' EXIT
fi

cargo build -q -p grue-test --release
rust=target/release/grue-test

now() { python3 -c 'import time; print(time.time())'; }

# run_group NAME STRICT PATH...
run_group() {
    name=$1 strict=$2
    shift 2
    t0=$(now)
    py_status=0
    uv run grue-test "$@" --no-color --trace "$work/$name/python" >"$work/$name.python.out" 2>&1 || py_status=$?
    t1=$(now)
    rs_status=0
    "$rust" "$@" --no-color --trace "$work/$name/rust" >"$work/$name.rust.out" 2>&1 || rs_status=$?
    t2=$(now)

    python3 - "$name" "$t0" "$t1" "$t2" <<'PY'
import sys
name, t0, t1, t2 = sys.argv[1], *map(float, sys.argv[2:])
print(f"[{name}] python grue-test: {t1 - t0:.1f}s   rust grue-test: {t2 - t1:.1f}s")
PY
    if [ "$py_status" != "$rs_status" ]; then
        echo "trace_conformance[$name]: exit status differs (python $py_status, rust $rs_status)" >&2
        exit 1
    fi
    if [ "$strict" = strict ] && [ "$py_status" != 0 ]; then
        tail -n 20 "$work/$name.rust.out"
        echo "trace_conformance[$name]: tests fail (exit $py_status)" >&2
        exit 1
    fi
    # Python walks the directory in filesystem order and Rust in sorted order, so
    # the suites print in a different order: compare them as sets of blocks.
    # (Traces are per file and do not depend on the order.)
    for side in python rust; do
        python3 - "$work/$name.$side.out" >"$work/$name.$side.sorted" <<'PY'
import sys
# A suite is a "Testing NAME" line and the lines up to the next one; the
# final "All N tests passed" line stays last.
lines = open(sys.argv[1], encoding="utf-8").read().split("\n")
final = [l for l in lines if l.startswith(("✓ All ", "✗ "))][-1:]
lines = [l for l in lines if l not in final]
suites, current = [], []
for line in lines:
    if line.startswith("Testing ") and current:
        suites.append(current)
        current = []
    current.append(line)
suites.append(current)
body = sorted("\n".join(s).strip("\n") for s in suites)
print("\n".join(body + final))
PY
    done
    if ! diff "$work/$name.python.sorted" "$work/$name.rust.sorted" >"$work/$name.out.diff"; then
        sed -n 1,30p "$work/$name.out.diff"
        echo "trace_conformance[$name]: printed output differs" >&2
        exit 1
    fi
    tail -n 1 "$work/$name.rust.out" | sed "s/^/[$name] /"
    if diff -r "$work/$name/python" "$work/$name/rust" >"$work/$name.diff"; then
        n=$(find "$work/$name/rust" -name '*.jsonl' | wc -l | tr -d ' ')
        lines=$(find "$work/$name/rust" -name '*.jsonl' -exec cat {} + | wc -l | tr -d ' ')
        echo "[$name] $n trace files, $lines steps, byte-identical"
    else
        cut -c1-300 "$work/$name.diff" | sed -n 1,40p
        echo "trace_conformance[$name]: Python and Rust traces DIFFER (TRACE_KEEP=1 keeps them)" >&2
        exit 1
    fi
}

if [ $# -gt 0 ]; then
    run_group custom strict "$@"
else
    run_group games strict games/
    run_group edge loose crates/grue-test/tests/fixtures/
fi
echo "trace_conformance: ok"
