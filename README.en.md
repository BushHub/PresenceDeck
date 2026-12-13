<p align="center">
  <a href="README.md"><img src="https://img.shields.io/badge/%D0%A0%D1%83%D1%81%D1%81%D0%BA%D0%B8%D0%B9-4A4754?style=for-the-badge" alt="Русский"></a>
  <a href="README.en.md"><img src="https://img.shields.io/badge/English-1E9E5A?style=for-the-badge" alt="English"></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-en-dark.png">
    <img src=".github/assets/banner-en-light.png" alt="PresenceDeck: Discord activity builder" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2A2833?style=flat-square" alt="License GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2A2833?style=flat-square" alt="Windows, macOS, Linux">
  <a href="https://discord.gg/ebush"><img src="https://img.shields.io/badge/Discord-BUSH-2A2833?style=flat-square&logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://t.me/bushsquad"><img src="https://img.shields.io/badge/Telegram-bushsquad-2A2833?style=flat-square&logo=telegram&logoColor=white" alt="Telegram"></a>
</p>

A desktop app for building your own Discord activity: text, images, timer
and buttons. Keep several profiles, preview them in the editor and switch
between them from the app or the tray. Formerly **BushPresence**.

> [!NOTE]
> 1.0 is in development. The old BushPresence 3.6.9 for Windows is in
> [Releases](https://github.com/BushHub/PresenceDeck/releases/tag/v.3.6.9).

## Features

- Works out of the box, no Developer Portal: pick an image from the built-in set, paste a link (GIF too) or go without one
- Profiles, switched in one click from the tray
- Live preview of the card while you edit
- All Rich Presence fields: activity type, images by URL, timer, party, buttons
- Reconnects to Discord on its own
- Light on memory: only a small core runs in the tray
- Autostart, auto-update, English and Russian
- Imports BushPresence 3.x settings

Your own Discord application is optional, for your own icon and uploaded
images: a guided setup picks up the Client ID and prepares the images. PresenceDeck
uses the official local RPC and never asks for your Discord token.

## Roadmap

- **1.1:** hotkeys, profiles per running app, away mode, rotating text, variables
- **1.2:** schedules, profile sharing, community gallery, Discord PTB and Canary, portable mode, CLI

## Building from source

You need [Rust](https://rustup.rs), Node.js 22 and the
[Tauri system libraries](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run tauri dev     # run with live reload of the interface
npm run tauri build   # installer for the current system
```

Before a pull request: `npm run format:check`, `npm run lint`, `npm run check`,
and in `src-tauri`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`. Idle memory and CPU are measured by `scripts/measure-idle.sh`
(Linux, macOS) or `scripts/measure-idle.ps1` (Windows).

## Contributing

Ideas and bugs go to [Issues](https://github.com/BushHub/PresenceDeck/issues).
Pull requests go to `dev`.

## License

[GPL-3.0](LICENSE). Not affiliated with Discord Inc.
