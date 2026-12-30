#!/bin/sh
# Compare the speed and the output with the Perl version.
# usage: bench.sh file
#
# atfold -w72 and -sw72 (against ansifold), atcolumn -DBP -w160 -C2 on the file, and zup on
# the first 5 lines of it.  PERL_ANSIFOLD, PERL_ANSICOLUMN and PERL_NUP
# are the commands to compare with (default: those in PATH).  The
# settings of the user are not read.
set -eu
file=${1:?usage: bench.sh file}
cd "$(dirname "$0")"
cargo build --release --quiet -p ansitext-tools -p zup-pager
exec python3 - "$file" <<'END'
import os, shlex, statistics, subprocess, sys, tempfile, time

file = sys.argv[1]
env = {k: v for k, v in os.environ.items()
       if not k.startswith(("ANSICOLOR", "NUP", "LESS")) and k not in ("COLORTERM", "TERM_BGCOLOR", "COLUMNS", "LINES")}
# 24 lines: without a terminal, ansicolumn of Perl takes 24 whatever LINES is
env.update(GETOPTEX_NO_USER_SETTINGS="1", COLUMNS="170", LINES="24")
five = tempfile.NamedTemporaryFile(suffix=".txt")
with open(file, "rb") as f:
    five.write(b"".join(f.readlines()[:5]))
five.flush()

def run(command, args):
    start = time.perf_counter()
    out = subprocess.run([*shlex.split(command), *args], stdout=subprocess.PIPE, stdin=subprocess.DEVNULL,
                         env=env, check=True).stdout
    return time.perf_counter() - start, out

perl_fold = os.environ.get("PERL_ANSIFOLD", "ansifold")
perl_column = os.environ.get("PERL_ANSICOLUMN", "ansicolumn")
perl_nup = os.environ.get("PERL_NUP", "nup")
cases = [
    ("atfold -w72", perl_fold, "target/release/atfold", ["-w72", file], 5),
    ("atfold -sw72", perl_fold, "target/release/atfold", ["-sw72", file], 5),
    ("atcolumn -DBP -w160 -C2", perl_column, "target/release/atcolumn", ["-DBP", "-w160", "-C2", file], 5),
    ("zup, 5 lines", perl_nup, "target/release/zup", ["--no-pager", "--no-highlight", five.name], 10),
]
failed = False
for name, perl, rust, args, n in cases:
    a, b = [], []
    for _ in range(n):
        t, want = run(perl, args)
        a.append(t)
        t, got = run(rust, args)
        b.append(t)
        failed |= got != want
    p, r = statistics.median(a), statistics.median(b)
    print(f"{name:20} perl {p * 1000:7.1f} ms   rust {r * 1000:6.1f} ms   x{p / r:5.1f}   "
          f"{'same' if got == want else 'DIFFERENT'} output")
sys.exit(failed)
END
