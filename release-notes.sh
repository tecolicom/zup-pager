#!/bin/bash
# Print what CHANGELOG.md has for a version: ./release-notes.sh VERSION
# Fail when it has nothing, or the version has no date yet.
set -eu
cd "$(dirname "$0")"
version=${1:?usage: release-notes.sh VERSION}
file=${CHANGELOG:-CHANGELOG.md}
head=$(awk -v v="$version" '$1 == "##" && $2 == v' "$file")
case $head in
*[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]) ;;
*) echo "release-notes.sh: no version $version with a date in $file" >&2; exit 1 ;;
esac
notes=$(awk -v v="$version" '$1 == "##" { on = $2 == v; next } on' "$file" | sed '/./,$!d')
if [ -z "$notes" ]; then
    echo "release-notes.sh: nothing is written of $version in $file" >&2
    exit 1
fi
printf '%s\n' "$notes"
