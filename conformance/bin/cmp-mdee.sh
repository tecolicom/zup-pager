#!/bin/bash
# cmp-mdee.sh [-c] [-w WIDTH] [-s STYLE] FILE...
#
# Draw each FILE with the Perl mdee and with zup at level 2, in the
# same style (filter; cat, which folds; or nup, in panes without the
# pager), and show them side by side with zup -V.  With -c, count the lines which differ without the
# colors instead, a line for each file.
#
# The Perl mdee reads no settings of the user: GETOPTEX_NO_USER_SETTINGS,
# and HOME an empty directory for its config.sh.  ZUP is
# the command of the Rust side (default: those of target/release).
# A command which fails, or writes to the standard error, is told
# apart from the differences: FAIL and its message, and the status 1.
set -eu
here=$(cd "$(dirname "$0")/../.." && pwd)
: ${ZUP:=$here/target/release/zup}
unset NUP_OPTS ZUP_OPTS
count= width=80 style=filter
while getopts cw:s: o; do
    case $o in
        c) count=1 ;;
        w) width=$OPTARG ;;
        s) style=$OPTARG ;;
        *) exit 2 ;;
    esac
done
shift $((OPTIND - 1))
home=$(mktemp -d)
work=$(mktemp -d)
trap 'rm -rf "$home" "$work"' EXIT
uncolor() {
    perl -pe 's/\e\[[\d;:]*[mK]//g; s/\e\]8;;[^\e\a]*(?:\e\\|\a)//g; s/\e\]2674;[^\e\a]*(?:\e\\|\a)//g'
}
# the style nup goes to no pager
perl_opts=() rust_opts=()
[[ $style == nup ]] && perl_opts=(--pager=) rust_opts=(--no-pager)
status=0
for f in "$@"; do
    failed=
    HOME=$home GETOPTEX_NO_USER_SETTINGS=1 mdee ${perl_opts[@]+"${perl_opts[@]}"} --mode=light --style=$style -w $width "$f" \
        > "$work/perl" 2> "$work/perl.err" || failed+=" mdee($?)"
    GETOPTEX_NO_USER_SETTINGS=1 "$ZUP" ${rust_opts[@]+"${rust_opts[@]}"} --mode=light --style=$style --level=2 -w $width "$f" \
        > "$work/rust" 2> "$work/rust.err" || failed+=" zup($?)"
    [[ -s $work/perl.err ]] && failed+=" mdee(stderr)"
    [[ -s $work/rust.err ]] && failed+=" zup(stderr)"
    if [[ $failed ]]; then
        printf ' FAIL %s:%s\n' "$(basename "$f")" "$failed"
        sed 's/^/      /' "$work/perl.err" "$work/rust.err" | head -10
        status=1
        continue
    fi
    if [[ $count ]]; then
        n=$(diff <(uncolor < "$work/perl") <(uncolor < "$work/rust") | grep -c '^[<>]') || true
        printf '%5d %s\n' "$n" "$(basename "$f")"
    else
        GETOPTEX_NO_USER_SETTINGS=1 "$ZUP" -V --no-pager -w $((width * 2 + 8)) "$work/perl" "$work/rust"
    fi
done
exit $status
