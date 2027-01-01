#!/bin/bash
# Make the archive of a target by dist.sh, and see that what is in it
# works: ./dist-test.sh TARGET [TAG]
#
# The archive which is tested stays in dist/.
set -eu
cd "$(dirname "$0")"
target=${1:?usage: dist-test.sh TARGET [TAG]}
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
name=zup-$version-$target
fail() { echo "dist-test: $*" >&2; exit 1; }

# the tag of another version makes nothing
rm -f "dist/$name.tar.gz"
if ./dist.sh "$target" zup-v9.9.9 2>/dev/null; then fail "a wrong tag is taken"; fi
test ! -e "dist/$name.tar.gz" || fail "an archive of a wrong tag"

out=$(./dist.sh "$target" "${2:-zup-v$version}")
test "$out" = "dist/$name.tar.gz" || fail "the name is '$out'"

want=$(printf "$name/%s\n" LICENSE README.md THIRD-PARTY-LICENSES zup zup.1)
have=$(tar tzf "$out" | grep -v '/$' | LC_ALL=C sort)
test "$have" = "$want" || fail "the archive has: $have"

# GNU tar warns of the attributes of macOS
test "$(gzip -dc "$out" | LC_ALL=C grep -ac 'xattr\.' || true)" = 0 || fail "attributes of files in the archive"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tar xzf "$out" -C "$tmp"
zup=$tmp/$name/zup
test "$("$zup" --version)" = "Version: $version" || fail "--version"
"$zup" --pager= "$tmp/$name/README.md" | grep -q Install || fail "README.md is not shown"

# colors without skylighting
echo 'my $x = "a";' >"$tmp/a.pl"
PATH=/usr/bin:/bin "$zup" --no-pager "$tmp/a.pl" | grep -q $'\e\\[38;[0-9;]*m\$x' || fail "a.pl is not colored"

# the notices of the crates, the standard library, musl and the grammars
for w in "comrak" "Philip Jackson" "The Rust Standard Library" "musl as a whole" "emacs-lisp (ISC)"; do
    grep -q "$w" "$tmp/$name/THIRD-PARTY-LICENSES" || fail "no notice of $w"
done

# only the libraries which every system has
case $target in
*-apple-darwin)
    libs=$(otool -L "$zup") || fail "otool"
    libs=$(sed 1d <<<"$libs" | awk '{print $1}' | grep -v -e '^/usr/lib/' -e '^/System/' || true) ;;
*)
    libs=$(readelf -dl "$zup") || fail "readelf"
    libs=$(grep -e NEEDED -e INTERP <<<"$libs" || true) ;;
esac
test -z "$libs" || fail "it needs $libs"
echo "dist-test: $out: ok"
