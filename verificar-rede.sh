#!/usr/bin/env bash
# Falha se a versão de uso incluir crate de rede ou se o app tentar usar a internet ao abrir.
# Uso: ./verificar-rede.sh (abre a janela por 5 segundos; exige sessão gráfica)
set -euo pipefail
cd "$(dirname "$0")"

proibidas='^(rune-http|rune-update|rune-ui-http|rune-ui-update|reqwest|hyper|ureq|curl|rustls|native-tls|openssl|tokio|quinn|h2)$'
arvore=$(cargo tree --locked -e normal --prefix none --format '{lib}' | sed 's/ (\*)$//' | tr _ - | sort -u)
grep -qx rune <<<"$arvore" || { echo "FALHOU: não li a árvore de dependências" >&2; exit 1; }
if grep -E "$proibidas" <<<"$arvore"; then
    echo "FALHOU: dependência de rede na versão de uso" >&2
    exit 1
fi

cargo build --release --locked
# Rede isolada em que todo endereço leva ao próprio computador: nada sai, e o kernel conta cada tentativa.
unshare -rn bash -euo pipefail -c '
    ip link set lo up
    ip route add local default dev lo
    ip -6 route add local default dev lo
    tentativas() {
        awk "/^Tcp: [0-9-]/ {t=\$6} /^Udp: [0-9]/ {u=\$5} END {print t+u}" /proc/net/snmp
    }
    tentativas6() { awk "\$1==\"Udp6OutDatagrams\" {print \$2}" /proc/net/snmp6; }
    ./target/release/lacre & app=$!
    trap "kill $app 2>/dev/null || true" EXIT
    sleep 5
    kill -0 $app 2>/dev/null || { echo "FALHOU: o app fechou sozinho" >&2; exit 1; }
    n=$(( $(tentativas) + $(tentativas6) ))
    [ "$n" -eq 0 ] || { echo "FALHOU: $n tentativas de rede" >&2; exit 1; }
    # Controle: uma conexão TCP e um pacote UDP de propósito precisam aparecer na contagem.
    (exec 3<>/dev/tcp/192.0.2.1/443) 2>/dev/null || true
    (echo x > /dev/udp/192.0.2.1/53) 2>/dev/null || true
    [ "$(tentativas)" -ge 2 ] || { echo "FALHOU: a contagem de tentativas não funciona" >&2; exit 1; }
'
echo "OK: sem crate de rede, e o app abriu sem nenhuma tentativa de conexão"
