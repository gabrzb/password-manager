#!/usr/bin/env bash
# Usage: ./release.sh X.Y.Z             set the version, commit and tag it
#        ./release.sh --check vX.Y.Z    do the files agree with the tag?
#        ./release.sh --notes X.Y.Z     print the CHANGELOG section of a version
set -euo pipefail
cd "$(dirname "$0")"

manifest=android/AndroidManifest.xml
cert=android/signing-cert.sha256
files="Cargo.toml android/Cargo.toml Cargo.lock $manifest CHANGELOG.md"
# Minor and patch stop at 99 so that versionCode always grows with the version.
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]?)\.(0|[1-9][0-9]?)$'

die() { echo "FAILED: $*" >&2; exit 1; }
code() {
    local major minor patch
    IFS=. read -r major minor patch <<<"$1"
    echo $((major * 10000 + minor * 100 + patch))
}
cargo_version() { sed -n 's/^version = "\(.*\)"$/\1/p' "$1"; }
lock_version() {
    awk -v name="name = \"$1\"" -F'"' '$0 == name { getline; print $2 }' Cargo.lock
}
# The body of a CHANGELOG section, without the blank lines around it.
section() {
    awk -v head="## [$1]" '/^## \[/ { on = index($0, head) == 1; next }
        on && (NF || body) { body = 1; print }' CHANGELOG.md
}

check() {
    local tag=$1 version=${1#v}
    [[ $tag == v* && $version =~ $semver ]] || die "$tag is not a vX.Y.Z tag"
    [ "$(cargo_version Cargo.toml)" = "$version" ] || die "Cargo.toml is not at $version"
    [ "$(cargo_version android/Cargo.toml)" = "$version" ] || die "android/Cargo.toml is not at $version"
    [ "$(lock_version keepo)" = "$version" ] || die "keepo in Cargo.lock is not at $version"
    [ "$(lock_version keepo-android)" = "$version" ] || die "keepo-android in Cargo.lock is not at $version"
    grep -q "android:versionName=\"$version\"" "$manifest" || die "versionName is not $version"
    grep -q "android:versionCode=\"$(code "$version")\"" "$manifest" || die "versionCode is not $(code "$version")"
    grep -Eq "^## \[${version//./\\.}\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$" CHANGELOG.md ||
        die "CHANGELOG.md has no dated section for $version"
    [ -n "$(section "$version")" ] || die "the CHANGELOG section for $version is empty"
}

edit() {
    local new
    new=$(sed "$1" "$2")
    printf '%s\n' "$new" >"$2"
}

release() {
    local version=$1 tag=v$1 current last head new
    [[ $version =~ $semver ]] || die "expected X.Y.Z, with minor and patch up to 99, got '$version'"
    [ "$(git symbolic-ref -q --short HEAD)" = main ] || die "not on branch main"
    [ -z "$(git status --porcelain --untracked-files=no)" ] || die "there are uncommitted changes"
    git ls-files --error-unmatch "$cert" >/dev/null 2>&1 || die "$cert is not committed (see README, Releasing)"
    [[ $(cat "$cert") =~ ^[0-9a-f]{64}$ ]] || die "$cert is not one line of 64 lowercase hex digits"
    current=$(cargo_version Cargo.toml)
    [ "$(code "$version")" -ge "$(code "$current")" ] || die "$version is lower than $current"
    last=$(git tag -l 'v*' | sed 's/^v//' | { grep -E "$semver" || true; } |
        sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)
    [ -z "$last" ] || [ "$(code "$version")" -gt "$(code "$last")" ] || die "$version is not higher than v$last"
    grep -qx '## \[Unreleased\]' CHANGELOG.md || die "CHANGELOG.md has no Unreleased section"
    section Unreleased | grep -v '^###' | grep '[^[:space:]]' >/dev/null ||
        die "nothing under Unreleased in CHANGELOG.md"
    ! grep -q "^## \[${version//./\\.}\]" CHANGELOG.md || die "CHANGELOG.md already has $version"

    # The tree was clean, so restoring these files undoes a release that fails halfway.
    head=$(git rev-parse HEAD)
    trap "git reset -q $head && git checkout -q -- $files" EXIT

    edit "s/^version = \".*\"/version = \"$version\"/" Cargo.toml
    edit "s/^version = \".*\"/version = \"$version\"/" android/Cargo.toml
    edit "s/android:versionName=\"[^\"]*\"/android:versionName=\"$version\"/" "$manifest"
    edit "s/android:versionCode=\"[^\"]*\"/android:versionCode=\"$(code "$version")\"/" "$manifest"
    new=$(awk -v head="## [$version] - $(date +%F)" '{ print }
        $0 == "## [Unreleased]" { print ""; print head }' CHANGELOG.md)
    printf '%s\n' "$new" >CHANGELOG.md
    cargo update --workspace --offline -q
    check "$tag"
    # shellcheck disable=SC2086
    git commit -qm "chore(release): $tag" -- $files
    git tag -a "$tag" -m "Keepo $version"
    trap - EXIT

    echo "Tagged $tag. To publish it:"
    echo "  git push --atomic origin main $tag"
}

case "${1:-} $#" in
    "--check 2") check "$2" ;;
    "--notes 2")
        notes=$(section "$2")
        [[ $2 =~ $semver && -n $notes ]] || die "no CHANGELOG section for $2"
        printf '%s\n' "$notes"
        ;;
    -*) die "unknown option or missing argument: $*" ;;
    *" 1") release "$1" ;;
    *) die "usage: ./release.sh X.Y.Z | --check vX.Y.Z | --notes X.Y.Z" ;;
esac
