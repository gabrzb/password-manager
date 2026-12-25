# Keepo

[![CI](https://github.com/gabrzb/password-manager/actions/workflows/ci.yml/badge.svg)](https://github.com/gabrzb/password-manager/actions/workflows/ci.yml)

A desktop password manager that works offline. Passwords, notes and Wi-Fi networks live in one encrypted file, wherever you choose to keep it. There is no account and no server.

![Keepo's password list, grouped by folder, with warnings for repeated and very common passwords, beside an open entry whose key has one mark for every character](assets/screenshots/passwords.png)

> [!WARNING]
> There is no password recovery. If you forget the vault password, or lose the key file when the vault requires one, you lose access to everything, including the backups.

Keepo was called Lacre before. It still opens `.lacre` vaults and backups, and moves the old preferences to the new folder.

It has had no external audit. The interface is in Brazilian Portuguese only. See [Installation](#installation).

## Features

- **Overview:** the first page shows entries as lock pins, as many as fit, starting with the passwords that need attention, which sit out of line. The entries you used last appear below.
- **Entries:** stores passwords, notes and Wi-Fi networks, with folders and search.
- **Two-factor codes:** generates TOTP codes from a site's key or `otpauth://` link.
- **Generator:** creates passwords of 8 to 64 characters, or of 4 to 9 Portuguese words.
- **Warnings:** points out passwords that are very common, short, repeated, weak or more than a year old. You can ignore a warning, or turn off the one about age. The check runs on your device.
- **History and trash:** keeps the last 10 passwords of each entry, and deleted entries for 30 days.
- **Backups:** copies the vault to another folder, on demand or daily. Automatic backups are off by default.
- **Import:** reads CSV files from Chrome, Firefox, Safari, Bitwarden and KeePassXC.
- **Preferences:** has four themes, adjustable text size, reduced motion, list order and the page to open first. On a computer, Keepo can also start when you log in.

| Unlocking | Generator | Security |
| --- | --- | --- |
| ![Unlock screen, with a key that pushes one more lock pin for each character typed](assets/screenshots/login.png) | ![Generator, with a safe dial that has one mark for each character](assets/screenshots/generator.png) | ![Security screen, where entries with the same password hang from one key](assets/screenshots/security.png) |

## Installation

Download the file for your system from the [releases page](https://github.com/gabrzb/password-manager/releases). If there is no release there yet, [build from source](#building-from-source).

| System | File | Needs |
| --- | --- | --- |
| Linux | `Keepo-X.Y.Z-linux-amd64.deb` or `Keepo-X.Y.Z-linux-x86_64.AppImage` | x86_64 and glibc 2.39 (Ubuntu 24.04 or newer) |
| Windows | `Keepo-X.Y.Z-setup.exe` | Windows 10 or newer, 64-bit |
| macOS | `Keepo-X.Y.Z-macos-arm64.dmg` | Apple Silicon, macOS 13 or newer. There is no Intel package |
| Android | `Keepo-X.Y.Z-android-arm64.apk` | Android 8 or newer, arm64 |
| iOS | None | CI checks that the code compiles, but there is no app yet |

- **Linux:** install the `.deb` with `sudo apt install ./Keepo-X.Y.Z-linux-amd64.deb`, which also installs the libraries it needs. The AppImage runs after `chmod +x`, but uses the system's own libraries. Their names on Ubuntu are `libfontconfig1`, `libvulkan1`, `libwayland-client0`, `libx11-6`, `libxcb1`, `libxkbcommon0` and `libxkbcommon-x11-0`.
- **Windows:** the package has no paid certificate, so Windows shows "Windows protected your PC". Click **More info**, then **Run anyway**. To uninstall, close Keepo first. Uninstalling keeps your vaults, backups and preferences.
- **macOS:** open the file and copy Keepo to Applications. The package has no paid certificate, so macOS blocks the app until you allow it in **System Settings > Privacy & Security**.
- **Android:** open the APK and allow installs from that source when asked.

> [!CAUTION]
> To update on Android, install the new APK over the old one. **Never uninstall first:** uninstalling deletes the vault. If you must uninstall, save a copy of the vault before.

On Android the vault lives inside the app. On the **Backup** page, **Salvar uma cópia** (Save a copy) writes one wherever you choose; there are no automatic backups there. A vault that requires a key file opens on Android, but you can only turn that requirement on from a computer.

### Checking a download

Each release has a `SHA256SUMS` file. Download it to the same folder as the package, then run:

```sh
sha256sum -c --ignore-missing SHA256SUMS       # Linux
shasum -a 256 -c --ignore-missing SHA256SUMS   # macOS
```

On Windows, run `Get-FileHash Keepo-X.Y.Z-setup.exe` in PowerShell and compare the result with that file's line in `SHA256SUMS`. Upper or lower case makes no difference.

### Building from source

You need stable [Rust](https://rustup.rs) and a C compiler, which builds the bundled SQLite. An internet connection is only needed to download the dependencies.

```sh
git clone https://github.com/gabrzb/password-manager.git
cd password-manager
cargo build --release --locked
./target/release/keepo
```

On Windows, the program is at `target\release\keepo.exe`. On Linux with X11, also install the `libxkbcommon-x11` library (`libxkbcommon-x11-0` on Ubuntu).

To build and run it on an Android device, install the [Rune](https://github.com/anomalyco/rune) command line and the tools listed in its `ANDROID.md`, then run:

```sh
rune android run --manifest-path android/Cargo.toml --abi arm64-v8a
```

A build you made has another key, so the official APK does not install over it: save a copy of the vault before switching, because you have to uninstall first.

## Getting started

1. Create a vault with a strong password: 12 or more characters with upper and lower case, a number and a symbol, or four or more unrelated words. Keepo ticks off each rule as you type, and refuses passwords that are easy to guess, in English or Portuguese.
2. To bring passwords from another program, export a CSV and click **Importar CSV** (Import CSV) on the **Todos os registros** (All entries) page. Delete the CSV afterwards, because it holds everything unprotected.
3. Under **Backup**, choose a folder, preferably on another disk.

Where a page needs explaining, the info button at the top right tells you more about it.

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New entry |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save the entry being edited |
| `Ctrl+L` | Lock the vault |

On macOS, use `Cmd` instead of `Ctrl`.

## Security

### How the vault is protected

1. Argon2id (256 MiB of memory, 3 passes) turns the vault password into a key. If the vault uses a key file, it goes into this step too.
2. That key unlocks a second, randomly generated key, which encrypts the entries.
3. Each entry is encrypted separately with XChaCha20-Poly1305. Keepo refuses to open the vault if an entry was altered or swapped with another.
4. An authenticated manifest covers the whole set of entries, so Keepo also refuses a vault where another program removed, added or rolled back an entry.

Changing the vault password also replaces the second key and encrypts everything again. Older backups still open with the password they were made with.

Vaults from before the manifest are upgraded the first time they open, and older versions of the program cannot open them afterwards.

### While the program is open

- The vault locks after 5 minutes without use, when the computer sleeps and when the screen is locked. Locking on minimize, or on leaving the app on Android, is optional.
- A copied password leaves the clipboard after 30 seconds, and a revealed password is hidden again after the same time. You can change these delays, and the one for locking, in the **Segurança** (Security) tab of **Preferências** (Preferences).
- From the third wrong password in a row, you have to wait before trying again, for up to 30 seconds.
- On Android, the app is hidden from screenshots and from the recent apps preview.
- On Linux and macOS, the program limits core dumps so that a crash does not write the open vault to disk.

### What it does not protect against

- **A compromised computer:** malware can read what you type, copy or show on the screen.
- **An old copy of the whole file:** if someone replaces the vault with an earlier copy of itself, Keepo cannot tell.
- **Unencrypted details:** the vault file reveals how many items it has and the approximate size of each. The preferences file stores the paths of vaults, backups and key files in plain text.
- **Shared folders on Windows:** anyone who can read the folder can copy the encrypted vault. On Linux and macOS, the file is created for your user only.

### Checking that it stays offline

```sh
./check-offline.sh --crates-only  # looks for network libraries in the dependencies
./check-offline.sh                # also opens the program and counts connection attempts
```

CI runs the first form. The second only works on Linux, in a graphical session.

## Files and backups

| What | Where |
| --- | --- |
| Vault (`.keepo`) | In the folder you choose |
| Preferences | `~/.config/keepo/settings.json`, or under `$XDG_CONFIG_HOME/keepo` |
| Backups | In the chosen folder, named like `Casa-20261222T120000Z.keepo` |

Each copy is reopened, decrypted and compared with the vault before it counts as a backup. When you restore one, the current vault is kept next to it with `-before-restore` in its name.

Automatic backups run at the chosen hour while the vault is open, and when the vault closes if something changed. Only they delete old copies. With the default retention of 1 year, Keepo keeps every copy from the last 48 hours, plus the newest copy from each of the last 7 days, 4 weeks and 12 months that have one.

## Development

Keepo is written in Rust, with its interface built on [Rune](https://github.com/anomalyco/rune) and its storage on SQLite.

```text
src/core/            encryption, vault, backups, import and generator, with no interface
src/ui/              state, shortcuts and dialogs
src/ui/screens/      one file per screen
src/ui/components/   parts shared by several screens
```

```sh
cargo test --locked
```

The `inspect` feature adds ready-made scenes with a fictional vault. The images in this README come from them:

```sh
cargo run --features inspect -- --scene one-time-code --snap assets/screenshots/passwords.png
```

The scenes are in [`src/ui/demo.rs`](src/ui/demo.rs). Do not enable `inspect` in builds you use with real data, because it opens an inspection socket.

### Releasing

1. Describe the changes under `Unreleased` in [`CHANGELOG.md`](CHANGELOG.md) and commit.
2. On `main`, run `./release.sh X.Y.Z`. It sets the version, commits and tags.
3. Push with the command it prints: `git push --atomic origin main vX.Y.Z`.

CI then tests, packages, opens each package (on Android, an x86_64 build of it) and drafts the release. Once the run has ended, check the draft and publish it.

If a tagged run fails for a passing reason or a wrong secret, fix the secret if needed and use **Re-run failed jobs**. If a file must change, release the next patch version.

`gh workflow run release.yml` rehearses all of this without creating a release. It also skips the version check, and signs only a copy of the APK, to test the key: the one it leaves for download has a throwaway key.

#### Android signing key

Set it up once, before the first release, with `keytool` (from a JDK) and `gh`, in the repository folder. Both ask for the password on screen.

```sh
keytool -genkeypair -storetype PKCS12 -keystore ~/keepo-release.keystore -alias keepo -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Keepo"
keytool -exportcert -keystore ~/keepo-release.keystore -alias keepo -file ~/keepo-cert.der
sha256sum ~/keepo-cert.der | cut -d' ' -f1 > android/signing-cert.sha256
base64 -w0 ~/keepo-release.keystore | gh secret set ANDROID_KEYSTORE_BASE64
gh secret set ANDROID_STORE_PASS
```

Commit `android/signing-cert.sha256`: `release.sh` refuses to run without it. Keep a copy of the key and its password outside GitHub: without them nobody can update the app without losing the vault.

## Credits

- Icons: [Phosphor Icons](https://phosphoricons.com), [MIT license](assets/icons/LICENSE)
- Font: Atkinson Hyperlegible Next, [SIL Open Font License 1.1](assets/fonts/OFL.txt)
- Portuguese words of the generator: BIP 39 list, [MIT license](assets/words/LICENSE)
- Common Portuguese passwords: a [list](assets/words/common-pt.txt) written for Keepo, under its own license

Each release also has a `THIRD-PARTY-LICENSES.txt` with the licenses of the code and assets in the packages, written by [`packaging/licenses.sh`](packaging/licenses.sh).

## License

Copyright 2026 gabrzb. Keepo's code is released under the [Apache License 2.0](LICENSE). The icons, font and word list keep the licenses listed under [Credits](#credits).
