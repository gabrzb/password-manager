#!/usr/bin/env bash
# Usage: packaging/licenses.sh >THIRD-PARTY-LICENSES.txt
# The license and notice texts of the code and assets compiled into the packages.
set -euo pipefail
cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# What each package compiles in: no dev or build dependencies.
for pair in keepo:x86_64-unknown-linux-gnu keepo:x86_64-pc-windows-msvc keepo:aarch64-apple-darwin \
    keepo-android:aarch64-linux-android; do
    cargo tree --locked -p "${pair%:*}" --target "${pair#*:}" -e normal --prefix none --format '{p}' >>"$tmp/tree"
done
docs=$(rustc --print sysroot)/share/doc/rust
runtime=$(sed -n 's|.*type2-runtime/releases/download/\([0-9]*\)/.*|\1|p' .github/workflows/release.yml)
cargo metadata --locked --format-version 1 >"$tmp/metadata"

python3 -I - "$tmp/tree" "$tmp/metadata" "$docs/COPYRIGHT-library.html" \
    "packaging/appimage-runtime-$runtime-licenses.txt" <<'PY'
import json, re, sys
from html.parser import HTMLParser
from pathlib import Path

# Anywhere in the name, for files such as Inter-LICENSE.txt and THIRD_PARTY_NOTICES.md.
NAME = re.compile(r"licen[cs]e|notice|copying|copyright|unlicense|(^|[-_])OFL", re.I)
ASSETS = ["assets/icons/LICENSE", "assets/fonts/OFL.txt", "assets/words/LICENSE"]

def named(paths):
    return [p for p in paths if p.is_file() and NAME.search(p.name) and p.suffix != ".rs"]

wanted = {tuple(line.split()[:2]) for line in open(sys.argv[1], encoding="utf-8") if line.strip()}
metadata = json.load(open(sys.argv[2], encoding="utf-8"))

texts, crates, missing = {}, [], []
def add(path, owner):
    text = path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
    texts.setdefault(text, []).append(f"{owner}: {path.name}")

for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
    name, version = package["name"], package["version"]
    if (name, "v" + version) not in wanted or package["id"] in metadata["workspace_members"]:
        continue
    folder = Path(package["manifest_path"]).parent
    files = set(named(folder.rglob("*")))
    if package["license_file"]:
        files.add(folder / package["license_file"])
    # A git workspace, such as Rune, keeps its license at the repository root.
    if (package["source"] or "").startswith("git+"):
        root = next(p for p in [folder, *folder.parents] if (p / ".git").exists())
        files.update(named(root.iterdir()))
    owner = f"{name} {version}"
    crates.append(f"{owner}: {package['license'] or 'see its license file'}")
    for path in sorted(files):
        add(path, owner)
    if not files:
        if not package["license"]:
            missing.append(owner)
        else:
            print(f"warning: no license file in {owner} ({package['license']})", file=sys.stderr)

if missing:
    sys.exit("FAILED: no license expression and no license file: " + ", ".join(missing))
for asset in ASSETS:
    add(Path(asset), asset.rsplit("/", 1)[0])
# Not a crate: the Android build puts it in the APK. LICENSE holds the unmodified Apache 2.0 text.
add(Path("LICENSE"), "Kotlin standard library (Android package), Apache-2.0")
add(Path(sys.argv[4]), "AppImage runtime (AppImage package)")

class Text(HTMLParser):
    """The page's text without its style and title."""
    text, skipped = "", False
    def handle_starttag(self, tag, attrs):
        self.skipped = tag in ("style", "title")
    def handle_endtag(self, tag):
        self.skipped = False
    def handle_data(self, data):
        if not self.skipped:
            self.text += data

page = Text()
page.feed(Path(sys.argv[3]).read_text(encoding="utf-8"))
standard = re.sub(r"[ \t]+\n", "\n", page.text)
standard = re.sub(r"\n{3,}", "\n\n", standard).strip()
if "Rust Standard Library" not in standard:
    sys.exit("FAILED: no license text for the Rust standard library")
texts[standard] = ["Rust standard library"]

sys.stdout.reconfigure(encoding="utf-8")
print("Third-party code and assets compiled into the Keepo packages.\n")
print(f"{len(crates)} crates:\n")
print("\n".join(crates))
for text, owners in texts.items():
    print("\n" + "=" * 78)
    print("\n".join(owners))
    print("=" * 78 + "\n")
    print(text)
PY
