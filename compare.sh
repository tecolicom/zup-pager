#!/bin/bash
# Run nup and zup, ansicolumn and atcolumn on the same examples, and show
# their outputs side by side, by ansicolumn -V.
# usage: compare.sh [-q] [case ...]
#
# The settings of the user (NUP_OPTS, also given to zup as ZUP_OPTS,
# nuprc, ansicolumnrc) are read, to
# see whether the usual output is the same.  The commands run without a
# terminal in 170x24 (80x24 for ansicolumn) and without a pager: without a terminal, the
# ansicolumn of Perl takes 24 lines whatever LINES is.  -q shows only
# whether the outputs are the same.
set -u
cd "$(dirname "$0")"
here=$PWD
input=${ANSI_CONFORMANCE_DIR:-$here/../conformance}/data/column-input
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cargo build --release --quiet -p zup-pager -p ansitext-tools || exit
# zup reads ZUP_OPTS, not NUP_OPTS; -A, which is the default of zup
# but not of nup, is turned off first, so that NUP_OPTS gives it
export ZUP_OPTS="--no-auto-paginate${NUP_OPTS:+ $NUP_OPTS}"
quiet=
if [ "${1:-}" = -q ]; then quiet=1; shift; fi

# name, command (nup or ac), standard input or -, arguments
cases='
one-column   nup - -C1 en.txt
two-column   nup - en.txt
auto         nup - -A -C1 en.txt
parallel     nup - -V en.txt yamanashi.txt
two-files    nup - en.txt yamanashi.txt
lateral      nup - -L en.txt
grid         nup - -G2x2 en.txt
box          nup - --bs=box en.txt
board        nup - --white-board en.txt
color        nup - color.txt
formfeed     nup - ff.txt
japanese     nup - yamanashi.txt
code         nup - --hi=sky code.pl
code-pandoc  nup - code.pl
runin        nup - --ac --runin=0 -- en.txt
empty        nup - empty.txt
stdin        nup en.txt
ac-cv        ac  - --cv en.txt
ac-default   ac  - -DBP -C2 -w160 en.txt
ac-parallel  ac  - -V en.txt yamanashi.txt
'

# without a terminal: ansicolumn of Perl takes 80x24, not COLUMNS and
# LINES, so they are not given to ansicolumn and atcolumn
detach() {
    env $size ANSI_RS_NO_TTY=1 perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV or die "$ARGV[0]: $!\n"' "$@"
}

same=0 differ=0
while read -r name command stdin args; do
    [ -n "$name" ] || continue
    if [ $# -gt 0 ]; then
        case " $* " in *" $name "*) ;; *) continue ;; esac
    fi
    case $command in
        nup) perl_cmd="nup --no-pager"; rust_cmd="$here/target/release/zup --no-pager"; size="COLUMNS=170 LINES=24" ;;
        ac)  perl_cmd="ansicolumn";     rust_cmd="$here/target/release/atcolumn"; size="-u COLUMNS -u LINES" ;;
    esac
    in=/dev/null
    [ "$stdin" = - ] || in=$input/$stdin
    # the arguments have no quotes
    (cd "$input" && detach $perl_cmd $args < "$in" > "$tmp/perl" 2>&1)
    (cd "$input" && detach $rust_cmd $args < "$in" > "$tmp/rust" 2>&1)
    if cmp -s "$tmp/perl" "$tmp/rust"; then
        result=same; same=$((same + 1))
    else
        result="DIFFERENT: $(cmp "$tmp/perl" "$tmp/rust" 2>&1)"; differ=$((differ + 1))
    fi
    echo "== $name: $command $args: $result"
    if [ -z "$quiet" ]; then
        (cd "$tmp" && GETOPTEX_NO_USER_SETTINGS=1 ansicolumn -V -H perl rust)
        echo
    fi
done <<END
$cases
END
echo "$same same, $differ different"
