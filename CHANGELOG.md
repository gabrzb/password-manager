# Changelog

All notable changes to Keepo are listed here. The format follows Keep a Changelog, and versions follow Semantic Versioning.

## [Unreleased]

## [0.1.1] - 2026-12-25

### Fixed

- On Windows, `keepo.exe` shows Keepo's icon.
- On Windows, uninstalling no longer takes a read-only `keepo.exe` for an open Keepo.
- On Linux, the `.deb` installs the icon under its real size.

## [0.1.0] - 2026-12-25

### Added

- Passwords, notes and Wi-Fi networks in one encrypted file, wherever you choose to keep it, with no account and no server.
- An overview that shows entries as lock pins, as many as fit, starting with the passwords that need attention.
- Folders and search.
- Two-factor (TOTP) codes from a site's key or `otpauth://` link.
- A generator for passwords of 8 to 64 characters, or of 4 to 9 Portuguese words.
- Warnings for passwords that are very common, short, repeated, weak or more than a year old, checked on your device.
- The last 10 passwords of each entry, and a trash that keeps deleted entries for 30 days.
- Backups to another folder, on demand or daily. Automatic backups are off by default, and Android has none.
- CSV import from Chrome, Firefox, Safari, Bitwarden and KeePassXC.
- Preferences for theme, text size, reduced motion, list order, the page to open first and, on a computer, starting at log in.
- A vault protected with Argon2id and XChaCha20-Poly1305, with an optional key file and a manifest that detects altered, removed or added entries.
- Automatic locking, clipboard clearing and a wait after repeated wrong passwords.
- Installers for Linux (`.deb` and AppImage), Windows and macOS (Apple Silicon), and an APK for Android 8 or newer (arm64).
- Released under the Apache License 2.0.
