#!/usr/bin/env bash
# Usage: ./release-test.sh
# Exercises release.sh in a throwaway clone, so this repository is never touched.
set -euo pipefail
cd "$(dirname "$0")"

src=$PWD
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git clone -q "$src" "$tmp/repo"
cp release.sh "$tmp/repo/"
cp CHANGELOG.md "$tmp/changelog"
cd "$tmp/repo"
# No remote, so that nothing here can ever push to the real repository.
git remote remove origin

# CI checks out in detached HEAD and has no identity.
git checkout -qB main
git config user.name test
git config user.email test@example.invalid
git config commit.gpgsign false
git config tag.gpgsign false
git config tag.forceSignAnnotated false
git config core.hooksPath .git/hooks
git tag -l | while read -r tag; do git tag -d "$tag" >/dev/null; done

# Back to the state before the first release, however many there have been since.
set_line() {
    sed "s/$1/$2/" "$3" >"$tmp/edit"
    cat "$tmp/edit" >"$3"
}
set_line '^version = ".*"' 'version = "0.1.0"' Cargo.toml
set_line '^version = ".*"' 'version = "0.1.0"' android/Cargo.toml
set_line 'versionName="[^"]*"' 'versionName="0.1.0"' android/AndroidManifest.xml
set_line 'versionCode="[^"]*"' 'versionCode="1"' android/AndroidManifest.xml
awk '/^## \[/ { skip = !/^## \[Unreleased\]/ } !skip { print }
    /^## \[Unreleased\]/ { print "\n- First release entry." }' "$tmp/changelog" >CHANGELOG.md
cargo update --workspace --offline -q
cert=android/signing-cert.sha256
rm -f "$cert"
git add -A
git commit -qm 'test: start'

fail() { echo "FAILED: $*" >&2; exit 1; }
state() { git rev-parse HEAD; git status --porcelain; git tag -l; git diff HEAD; }
refuses() {
    local why=$1 before
    shift
    before=$(state)
    if ./release.sh "$@" >"$tmp/out" 2>&1; then fail "accepted $why"; fi
    [ "$(state)" = "$before" ] || fail "changed the repository on $why"
}
releases() {
    local version=$1 code=$2
    ./release.sh "$version" >"$tmp/out" 2>&1 || { cat "$tmp/out" >&2; fail "refused $version"; }
    grep -q "git push .*v$version" "$tmp/out" || fail "no push command for $version"
    [ "$(git log -1 --format=%s)" = "chore(release): v$version" ] || fail "commit of $version"
    [ "$(git cat-file -t "v$version")" = tag ] || fail "v$version is not an annotated tag"
    [ -z "$(git status --porcelain --untracked-files=no)" ] || fail "$version left changes behind"
    grep -q "android:versionCode=\"$code\"" android/AndroidManifest.xml || fail "versionCode of $version"
    grep -qx "## \[$version\] - $(date +%F)" CHANGELOG.md || fail "no dated section for $version"
    ./release.sh --check "v$version" >/dev/null || fail "--check v$version"
}
add_entry() {
    awk -v entry="$1" '{ print } /^## \[Unreleased\]/ { print "\n- " entry }' CHANGELOG.md >"$tmp/edit"
    cat "$tmp/edit" >CHANGELOG.md
    git commit -qam 'test: entry'
}

# A made-up fingerprint: release.sh only checks its format.
fingerprint=$(printf '%064d' 0)
refuses 'a missing signing certificate' 0.1.0
echo "$fingerprint" >"$cert"
refuses 'an untracked signing certificate' 0.1.0
for bad in "${fingerprint:1}" "${fingerprint:1}A" "$fingerprint"$'\n'"$fingerprint"; do
    echo "$bad" >"$cert"
    git add "$cert"
    git commit -qm 'test: malformed certificate'
    refuses 'a malformed signing certificate' 0.1.0
done
echo "$fingerprint" >"$cert"
git commit -qam 'test: certificate'

refuses 'a version below the current one' 0.0.9

printf '#!/bin/sh\nexit 1\n' >.git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
refuses 'a failing commit' 0.1.0
rm .git/hooks/pre-commit

releases 0.1.0 100
[ "$(awk '/^## \[/ { n++; if (n == 2) exit } n == 1 && NF' CHANGELOG.md)" = '## [Unreleased]' ] ||
    fail 'Unreleased is not empty'
refuses 'an empty Unreleased section' 0.2.0

add_entry 'Second release entry.'
releases 0.2.0 200

add_entry 'Third release entry.'
for version in 0.1.9 0.2.0 1.2 v0.3.0 0.100.0 0.3.100 0.03.0; do
    refuses "$version" "$version"
done

echo >>README.md
refuses 'a dirty tracked file' 0.3.0
git checkout -q README.md

git checkout -qb other
refuses 'a branch other than main' 0.3.0
git checkout -q main

touch untracked
./release.sh --check v0.2.0 >/dev/null || fail '--check v0.2.0'
if ./release.sh --check v0.3.0 >/dev/null 2>&1; then fail '--check accepted v0.3.0'; fi
breaks() {
    local what=$1 script=$2 file=$3
    sed "$script" "$file" >"$tmp/edit"
    cat "$tmp/edit" >"$file"
    if ./release.sh --check v0.2.0 >/dev/null 2>&1; then fail "--check accepted a wrong $what"; fi
    git checkout -q "$file"
}
breaks 'android/Cargo.toml' 's/^version = .*/version = "0.1.9"/' android/Cargo.toml
breaks 'keepo in Cargo.lock' '/^name = "keepo"$/{n;s/.*/version = "0.1.9"/;}' Cargo.lock
breaks 'keepo-android in Cargo.lock' '/^name = "keepo-android"$/{n;s/.*/version = "0.1.9"/;}' Cargo.lock
breaks 'versionName' 's/versionName="0.2.0"/versionName="0.1.9"/' android/AndroidManifest.xml
breaks 'versionCode' 's/versionCode="200"/versionCode="199"/' android/AndroidManifest.xml
breaks 'undated CHANGELOG section' 's/^\(## \[0\.2\.0\]\).*/\1/' CHANGELOG.md

notes=$(./release.sh --notes 0.2.0)
[ "$notes" = '- Second release entry.' ] || fail "--notes 0.2.0 printed: $notes"
if ./release.sh --notes 0.3.0 >/dev/null 2>&1; then fail '--notes accepted 0.3.0'; fi

releases 0.3.0 300

echo OK
