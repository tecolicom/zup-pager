#!/bin/bash
# Test release-notes.sh and release-draft.sh, with a remote on the disk
# and a gh which does nothing on GitHub
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git init -q --bare "$tmp/remote"
git init -q "$tmp/work"
mkdir "$tmp/bin"
cat >"$tmp/bin/gh" <<'E'
#!/bin/sh
case $1 in
api) cat "$GH_LOG.tags" ;;
*) echo "$@" >>"$GH_LOG" ;;
esac
E
chmod +x "$tmp/bin/gh"
export GH_LOG=$tmp/log PATH=$tmp/bin:$PATH
cp "$here"/release-notes.sh "$here"/release-draft.sh "$tmp/work"
cd "$tmp/work"
git config user.name test
git config user.email test@example.com
git config commit.gpgsign false
git config tag.gpgsign false
git remote add origin "$tmp/remote"
echo /dist/ >.gitignore
log() { printf '%s\n' "$@" >CHANGELOG.md; }
commit() { git add -A && git commit -qm x --allow-empty; }
tag() { git tag -f "$@" >/dev/null && git push -qf origin --tags; }
archives() {
    rm -rf dist && mkdir dist
    for t in aarch64-apple-darwin x86_64-apple-darwin \
             aarch64-unknown-linux-musl x86_64-unknown-linux-musl; do
        echo "$t" >"dist/zup-1.2.3-$t.tar.gz"
    done
}
n=0
ok() { # ok NAME yes|no: a draft is made or not
    rm -f "$GH_LOG"
    if ./release-draft.sh zup-v1.2.3 >"$tmp/out" 2>&1; then got=yes; else got=no; fi
    made=$(if [ -e "$GH_LOG" ]; then echo yes; else echo no; fi)
    if [ "$got$made" != "$2$2" ]; then
        echo "not ok: $1: exit $got, made $made"; cat "$tmp/out"; exit 1
    fi
    n=$((n + 1))
}

: >"$GH_LOG.tags"
log '# Changelog' '' '## 1.2.3 - 2027-01-01' '' 'New.' '' '## 1.2.2 - 2026-01-01' '' 'Old.'
commit; archives; tag zup-v1.2.3
ok "a draft" yes
grep -q -- '--draft' "$GH_LOG"
grep -q 'New\.' "$GH_LOG"
if grep -q 'Old\.' "$GH_LOG"; then echo "not ok: notes of another version"; exit 1; fi
test "$(wc -l <dist/SHA256SUMS)" -eq 4
tag -a -m annotated zup-v1.2.3
ok "an annotated tag" yes
rm dist/*x86_64-apple*; ok "an archive is missing" no
archives; echo zup-v1.2.3 >"$GH_LOG.tags"; ok "there is a draft" no
: >"$GH_LOG.tags"
old=$(git rev-parse HEAD); commit; tag zup-v1.2.3; git checkout -q "$old"
ok "the tag is moved" no
git checkout -q -; git push -q origin :refs/tags/zup-v1.2.3; ok "no tag" no
tag zup-v1.2.3; ok "again" yes
log '## 1.2.3 - Unreleased' '' 'New.'; ok "no date" no
log '## 1.2.3 - 2027-01-01' '' '## 1.2.2 - 2026-01-01' '' 'Old.'; ok "no notes" no
log '## 1.2.2 - 2027-01-01' '' 'Old.'; ok "no version" no
echo "release-test: $n ok"
