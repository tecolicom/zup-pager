#!/bin/bash
# Make the archive of a release: ./dist.sh TARGET [TAG]
#
# It is dist/zup-VERSION-TARGET.tar.gz, and its name is printed.  With
# TAG, stop unless it is that of the version, zup-vVERSION.
set -eu
cd "$(dirname "$0")"
target=${1:?usage: dist.sh TARGET [TAG]}
tag=${2-}
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
if [ -n "$tag" ] && [ "$tag" != "zup-v$version" ]; then
    echo "dist.sh: the tag is $tag, and the version is $version" >&2
    exit 1
fi
name=zup-$version-$target
cargo build --release --locked --target "$target" -p zup-pager --bin zup >&2
rm -rf "dist/$name" "dist/$name.tar.gz"
mkdir -p "dist/$name"
bin=${CARGO_TARGET_DIR:-target}/$target/release/zup
install -m 755 "$bin" "dist/$name/zup"
install -m 644 docs/zup.1 LICENSE THIRD-PARTY-LICENSES README.md "dist/$name/"
# without the attributes of macOS, which GNU tar warns of
COPYFILE_DISABLE=1 tar --no-xattrs -czf "dist/$name.tar.gz" -C dist "$name"
rm -rf "dist/$name"
echo "dist/$name.tar.gz"
