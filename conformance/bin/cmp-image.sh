#!/bin/bash
# cmp-image.sh [-c] [-k DIR] [-w WIDTH] [-t ROWS] FILE...
#
# Draw the images of each FILE with the md module of the Perl greple,
# as mdee --style=filter calls it (image_inline=data, the terminal of
# WIDTH x ROWS), and with zup
# --image in the style filter, and show them side by side with zup -V.
# With -c, count the lines which differ instead, a line for each file.
# With -k, keep the outputs in DIR: NAME.perl and NAME.rust, as they
# are, and NAME.perl.txt and NAME.rust.txt, compared.
#
# The data of an image (its APC) is <APC>, a run of them one, and the
# color which tells the id of an image <IDn>, numbered as they come: the rows of the
# placeholders, their number and width and their place, are compared,
# not the data.  zup draws the images to a pipe, not to a file: its
# output goes through cat.  The Perl side reads no settings of the user.  ZUP is
# the command of the Rust side (default: that of target/release).
set -eu -o pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
: ${ZUP:=$here/target/release/zup}
unset NUP_OPTS ZUP_OPTS
count= keep= width=80 rows=40
while getopts ck:w:t: o; do
    case $o in
        c) count=1 ;;
        k) keep=$OPTARG ;;
        w) width=$OPTARG ;;
        t) rows=$OPTARG ;;
        *) exit 2 ;;
    esac
done
shift $((OPTIND - 1))
home=$(mktemp -d)
work=$(mktemp -d)
trap 'rm -rf "$home" "$work"' EXIT
normal() {
    perl -CSD -pe '
        s/(?:\e_G[^\e]*\e\\)+/<APC>/g;
        s{\e\[38;2;(\d+;\d+;\d+)m(?=\x{10EEEE})}{"<ID" . ($id{$1} //= ++$n) . ">"}ge;
        s/\e\[[\d;:]*[mK]//g;
        s/\e\]8;;[^\e\a]*(?:\e\\|\a)//g;
        s/\e\]2674;[^\e\a]*(?:\e\\|\a)//g;
        s/\x{10EEEE}\p{M}*/#/g'
}
status=0
for f in "$@"; do
    failed=
    # what mdee -n --style=filter gives greple, with the images
    HOME=$home GETOPTEX_NO_USER_SETTINGS=1 greple \
        "-Mmd::config(mode=light,table=1,table_trim=1,rule=1,hashed.h3=1,hashed.h4=1,hashed.h5=1,hashed.h6=1,omit=escape,table_cell_mark=‣,h4=\${base}U:2;D,image_types=png:jpeg:gif,image_inline=data,image_term=${width}x$rows)" \
        --cm 'emphasis_mark=sub{""}' --cm 'code_tick=sub{""}' --cm 'link_mark=sub{""}' --cm 'br_mark=sub{""}' \
        -- --filter --color=always "$f" > "$work/perl" 2> "$work/perl.err" || failed+=" greple($?)"
    HERDR_ENV=1 COLUMNS=$width LINES=$rows GETOPTEX_NO_USER_SETTINGS=1 ANSITEXT_NO_TTY=1 "$ZUP" --no-pager \
        --style=filter --level=2 --mode=light --image -w $width "$f" \
        2> "$work/rust.err" | cat > "$work/rust" || failed+=" zup($?)"
    [[ -s $work/perl.err ]] && failed+=" greple(stderr)"
    [[ -s $work/rust.err ]] && failed+=" zup(stderr)"
    if [[ $failed ]]; then
        printf ' FAIL %s:%s\n' "$(basename "$f")" "$failed"
        sed 's/^/      /' "$work/perl.err" "$work/rust.err" | head -10
        status=1
        continue
    fi
    normal < "$work/perl" > "$work/perl.txt"
    normal < "$work/rust" > "$work/rust.txt"
    if [[ $keep ]]; then
        for k in perl rust perl.txt rust.txt; do
            cp "$work/$k" "$keep/$(basename "$f" .md).$k"
        done
    fi
    if [[ $count ]]; then
        n=$(diff "$work/perl.txt" "$work/rust.txt" | grep -c '^[<>]') || true
        printf '%5d %s\n' "$n" "$(basename "$f")"
    else
        GETOPTEX_NO_USER_SETTINGS=1 "$ZUP" -V --no-pager -w $((width * 2 + 8)) "$work/perl.txt" "$work/rust.txt"
    fi
done
exit $status
