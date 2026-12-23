# Lacre

[![CI](https://github.com/gabrzb/password-manager/actions/workflows/ci.yml/badge.svg)](https://github.com/gabrzb/password-manager/actions/workflows/ci.yml)

Gerenciador de senhas para computador que funciona sem internet. Senhas, notas e redes Wi-Fi ficam em um arquivo cifrado, no lugar que você escolher. Não há conta nem servidor.

![Lista de senhas do Lacre, separada por pastas, com avisos de senha repetida e muito comum](assets/screenshots/passwords.png)

> [!WARNING]
> Não existe recuperação de senha. Quem esquece a senha do cofre, ou perde o arquivo-chave quando ele é exigido, perde o acesso a tudo, inclusive aos backups.

O Lacre está na versão 0.1.0, não passou por auditoria externa e ainda não tem instalador: é preciso [compilar](#instalação).

## O que ele faz

- **Registros:** guarda senhas, notas e redes Wi-Fi, com pastas e busca.
- **Códigos de duas etapas:** gera o código TOTP a partir da chave ou do link `otpauth://` do site.
- **Gerador:** sorteia senhas de 8 a 64 caracteres ou de 4 a 9 palavras em português.
- **Avisos:** aponta senhas muito comuns, curtas, repetidas, fracas ou com mais de 1 ano. A conta é feita no seu computador.
- **Histórico e lixeira:** guarda as 10 últimas senhas de cada registro e mantém os excluídos por 30 dias.
- **Backup:** copia o cofre para outra pasta, quando você mandar ou todo dia. O automático vem desligado.
- **Importação:** lê o CSV do Chrome, Firefox, Safari, Bitwarden e KeePassXC.
- **Aparência:** tem quatro temas, texto ajustável e opção de reduzir o movimento.

| Abrir o cofre | Gerador | Segurança |
| --- | --- | --- |
| ![Tela de abertura, com um pino de fechadura para cada caractere digitado](assets/screenshots/login.png) | ![Gerador, com a senha sorteada desenhada como o corte de uma chave](assets/screenshots/generator.png) | ![Tela de segurança, com as senhas que pedem atenção](assets/screenshots/security.png) |

## Instalação

Você precisa do [Rust](https://rustup.rs) estável e de um compilador C, usado para o SQLite embutido. A internet só é necessária para baixar as dependências.

```sh
git clone https://github.com/gabrzb/password-manager.git
cd password-manager
cargo build --release --locked
./target/release/lacre
```

No Windows, o programa fica em `target\release\lacre.exe`. No Linux com X11, instale também a biblioteca `libxkbcommon-x11` (`libxkbcommon-x11-0` no Ubuntu).

| Sistema | Situação |
| --- | --- |
| Linux, Windows e macOS | Compilados e testados no CI |
| Android e iOS | O CI confere que o código compila, mas ainda não há aplicativo |

## Primeiros passos

1. Crie um cofre com uma senha forte. Quatro ou mais palavras que não combinam entre si funcionam bem.
2. Para trazer senhas de outro programa, exporte um CSV e clique em **Importar CSV**, na página **Todos os registros**. Depois apague o CSV, porque ele guarda tudo sem proteção.
3. Em **Backup**, escolha uma pasta, de preferência em outro disco.

| Atalho | Ação |
| --- | --- |
| `Ctrl+N` | Novo registro |
| `Ctrl+F` | Buscar |
| `Ctrl+S` | Salvar o registro em edição |
| `Ctrl+L` | Bloquear o cofre |

No macOS, use `Cmd` no lugar de `Ctrl`.

## Segurança

### Como o cofre é protegido

1. O Argon2id (256 MiB de memória, 3 passagens) transforma a senha do cofre em uma chave. Se houver arquivo-chave, ele entra nessa conta.
2. Essa chave abre outra, sorteada na criação do cofre, que cifra os registros.
3. Cada registro é cifrado separadamente com XChaCha20-Poly1305. O Lacre recusa o cofre se um registro tiver sido alterado ou trocado por outro.

Trocar a senha do cofre também troca a chave dos registros e cifra tudo de novo. Os backups antigos continuam abrindo com a senha da época em que foram feitos.

### Com o programa aberto

- O cofre bloqueia após 5 minutos sem uso, quando o computador dorme e quando a tela é bloqueada. Bloquear ao minimizar é opcional.
- A senha copiada sai da área de transferência em 30 segundos, e a senha mostrada volta a ficar escondida no mesmo tempo. Dá para mudar os dois prazos.
- A partir da terceira senha errada seguida, é preciso esperar antes de tentar de novo, até 30 segundos.
- No Linux e no macOS, o programa limita os despejos de memória para que uma falha não grave o cofre aberto no disco.

### O que ele não protege

- **Computador invadido:** um programa malicioso pode ler o que você digita, copia ou mostra na tela.
- **Dados fora da cifra:** o arquivo do cofre revela quantos itens existem e o tamanho aproximado de cada um. O arquivo de preferências guarda, sem cifra, os caminhos dos cofres, dos backups e do arquivo-chave.
- **Pastas compartilhadas no Windows:** quem pode ler a pasta pode copiar o cofre cifrado. No Linux e no macOS, o arquivo é criado só para o seu usuário.

### Conferindo que ele não usa a rede

```sh
./check-offline.sh --crates-only  # procura bibliotecas de rede nas dependências
./check-offline.sh                # também abre o programa e conta tentativas de conexão
```

O CI roda a primeira forma. A segunda só funciona no Linux, em uma sessão gráfica.

## Arquivos e backups

| O quê | Onde |
| --- | --- |
| Cofre (`.lacre`) | Na pasta que você escolher |
| Preferências | `~/.config/lacre/settings.json`, ou em `$XDG_CONFIG_HOME/lacre` |
| Backups | Na pasta escolhida, como `Casa-20261222T120000Z.lacre` |

Cada cópia é reaberta, decifrada e comparada com o cofre antes de valer como backup. Ao restaurar, o cofre atual é guardado ao lado com `-before-restore` no nome.

O backup automático roda no horário escolhido, com o cofre aberto, e ao fechar o cofre se algo mudou. Só ele apaga cópias antigas. No prazo padrão, de 1 ano, ficam todas as das últimas 48 horas e a mais recente de cada um dos últimos 7 dias, 4 semanas e 12 meses com cópias.

## Desenvolvimento

O Lacre é escrito em Rust, com interface em [Rune](https://github.com/anomalyco/rune) e armazenamento em SQLite.

```text
src/core/            cifra, cofre, backup, importação e gerador, sem interface
src/ui/              estado, atalhos e diálogos
src/ui/screens/      uma tela por arquivo
src/ui/components/   peças usadas em várias telas
```

```sh
cargo test --locked
```

A feature `inspect` traz cenas prontas com um cofre fictício. É assim que as imagens deste README são geradas:

```sh
cargo run --features inspect -- --scene passwords --snap assets/screenshots/passwords.png
```

As cenas estão em [`src/ui/demo.rs`](src/ui/demo.rs). Não use `inspect` em builds de uso real, porque ela abre um socket de inspeção.

## Créditos

- Ícones: [Phosphor Icons](https://phosphoricons.com), [licença MIT](assets/icons/LICENSE)
- Fonte: Atkinson Hyperlegible Next, [SIL Open Font License 1.1](assets/fonts/OFL.txt)
- Palavras em português: lista BIP 39, [licença MIT](assets/words/LICENSE)

## Licença

O código do Lacre é distribuído sob a [licença MIT](LICENSE). Os ícones, a fonte e a lista de palavras seguem as licenças citadas em [Créditos](#créditos).
