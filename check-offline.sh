#!/usr/bin/env bash
# Usage: ./check-offline.sh [--crates-only]
# Without the flag it also opens the window for 5 seconds, which needs a graphical session.
set -euo pipefail
cd "$(dirname "$0")"

forbidden='^(rune-http|rune-update|rune-ui-http|rune-ui-update|reqwest|hyper|ureq|curl|rustls|native-tls|openssl|tokio|quinn|h2)$'
# Each platform pulls its own crates, so each one is checked.
for target in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-apple-darwin aarch64-apple-ios \
    aarch64-linux-android; do
    crates=$(cargo tree --locked -e normal --target "$target" --prefix none --format '{lib}' | sed 's/ (\*)$//' | tr _ - | sort -u)
    grep -qx rune <<<"$crates" || { echo "FAILED: could not read the dependency tree for $target" >&2; exit 1; }
    if grep -E "$forbidden" <<<"$crates"; then
        echo "FAILED: network crate in the $target build" >&2
        exit 1
    fi
done
if [ "${1:-}" = --crates-only ]; then
    echo "OK: no network crates"
    exit 0
fi

cargo build --release --locked
# Every address routes to loopback, so the kernel counts each attempt and nothing leaves.
unshare -rn bash -euo pipefail -c '
    ip link set lo up
    ip route add local default dev lo
    ip -6 route add local default dev lo
    attempts() {
        awk "/^Tcp: [0-9-]/ {t=\$6} /^Udp: [0-9]/ {u=\$5} END {print t+u}" /proc/net/snmp
    }
    attempts6() { awk "\$1==\"Udp6OutDatagrams\" {print \$2}" /proc/net/snmp6; }
    ./target/release/lacre & app=$!
    trap "kill $app 2>/dev/null || true" EXIT
    sleep 5
    kill -0 $app 2>/dev/null || { echo "FAILED: the app exited" >&2; exit 1; }
    n=$(( $(attempts) + $(attempts6) ))
    [ "$n" -eq 0 ] || { echo "FAILED: $n network attempts" >&2; exit 1; }
    # Positive control: deliberate traffic must show up in the counters.
    (exec 3<>/dev/tcp/192.0.2.1/443) 2>/dev/null || true
    (echo x > /dev/udp/192.0.2.1/53) 2>/dev/null || true
    [ "$(attempts)" -ge 2 ] || { echo "FAILED: attempt counting is broken" >&2; exit 1; }
'
echo "OK: no network crates and no connection attempts"
