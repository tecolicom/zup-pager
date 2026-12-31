#!/bin/bash
# Make a draft of the release on GitHub: ./release-draft.sh TAG
#
# dist/ has the archives, which are built from HEAD.  Nothing is made
# unless all of them are there, the tag on GitHub is of HEAD, and the tag
# has neither a release nor a draft yet.
set -euo pipefail
cd "$(dirname "$0")"
tag=${1:?usage: release-draft.sh TAG}
version=${tag#zup-v}
fail() { echo "release-draft.sh: $*" >&2; exit 1; }

notes=$(./release-notes.sh "$version")

cd dist
files=()
for target in aarch64-apple-darwin x86_64-apple-darwin \
              aarch64-unknown-linux-musl x86_64-unknown-linux-musl; do
    file=zup-$version-$target.tar.gz
    test -s "$file" || fail "no dist/$file"
    files+=("$file")
done
if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
"${sum[@]}" "${files[@]}" >SHA256SUMS
"${sum[@]}" -c SHA256SUMS >&2

# A run of an old commit can be run again after the tag is moved.  The
# line with ^{} is the commit of an annotated tag.
head=$(git rev-parse 'HEAD^{commit}')
at=$(git ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}" | awk 'END { print $1 }')
test "$at" = "$head" || fail "$tag is at ${at:-nothing}, and the archives are of $head"

# gh makes a second draft of the same tag without a word
old=$(gh api --paginate 'repos/{owner}/{repo}/releases' --jq '.[].tag_name')
if grep -qxF -- "$tag" <<<"$old"; then
    fail "$tag has a release or a draft: delete the draft, and run again"
fi
gh release create "$tag" --draft --verify-tag --title "zup $version" \
    --notes "$notes" -- "${files[@]}" SHA256SUMS
