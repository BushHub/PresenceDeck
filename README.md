<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-en-dark.png">
    <img src=".github/assets/banner-en-light.png" alt="PresenceDeck: Discord activity builder" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2A2833?style=flat-square" alt="GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2A2833?style=flat-square" alt="Windows, macOS, Linux">
  <img src="https://img.shields.io/badge/status-1.0%20in%20development-F5B83D?style=flat-square" alt="1.0 in development">
  <a href="https://discord.gg/pGXSVaAWxs"><img src="https://img.shields.io/badge/community-Discord-2A2833?style=flat-square" alt="Discord"></a>
</p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a></p>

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

## Contributing

Ideas and bugs go to [Issues](https://github.com/BushHub/PresenceDeck/issues).
Pull requests go to `dev`.

## License

[GPL-3.0](LICENSE). Not affiliated with Discord Inc.
