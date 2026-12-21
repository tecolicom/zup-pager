#!/bin/sh
# Compare the speed and the output with the Perl version.
# usage: bench.sh file
#
# PERL_ANSIFOLD is the command to compare with (default: ansifold in PATH).
set -eu
file=${1:?usage: bench.sh file}
cd "$(dirname "$0")"
cargo build --release --quiet
exec python3 - "$file" "${PERL_ANSIFOLD:-ansifold}" target/release/ansifold <<'END'
import shlex, statistics, subprocess, sys, time

file, perl, rust = sys.argv[1:]

def run(command, option):
    start = time.perf_counter()
    out = subprocess.run([*shlex.split(command), option, file], stdout=subprocess.PIPE, check=True).stdout
    return time.perf_counter() - start, out

failed = False
for option in ("-w72", "-sw72"):
    a, b = [], []
    for _ in range(5):
        t, want = run(perl, option)
        a.append(t)
        t, got = run(rust, option)
        b.append(t)
        failed |= got != want
    p, r = statistics.median(a), statistics.median(b)
    print(f"{option:6} perl {p * 1000:7.1f} ms   rust {r * 1000:6.1f} ms   x{p / r:.1f}   "
          f"{'same' if got == want else 'DIFFERENT'} output")
sys.exit(failed)
END
