<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-en-dark.png">
    <img src=".github/assets/banner-en-light.png" alt="PresenceDeck: custom Discord Rich Presence with profiles, a live preview and quick controls in the tray" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2A2833?style=flat-square" alt="License: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2A2833?style=flat-square" alt="Platforms: Windows, macOS, Linux">
  <img src="https://img.shields.io/badge/status-1.0%20in%20development-F5B83D?style=flat-square" alt="Status: 1.0 in development">
  <a href="https://discord.gg/pGXSVaAWxs"><img src="https://img.shields.io/badge/community-Discord-2A2833?style=flat-square" alt="Community on Discord"></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русский</a>
</p>

PresenceDeck sets a custom activity on your Discord profile: your own text,
images, timer and buttons. Keep several profiles, see exactly how the card
will look before you apply it, and switch everything from a small panel next
to the tray.

PresenceDeck was previously called **BushPresence**. Version 1.0 is a full
rewrite in Rust and Tauri: a small download, low memory use while it sits in
the tray, and the same app on Windows, macOS and Linux.

> [!NOTE]
> PresenceDeck 1.0 is in development and there is no build yet. The last
> release of the old app, BushPresence 3.6.9 for Windows, is still available on
> the [Releases](https://github.com/BushHub/PresenceDeck/releases/tag/v.3.6.9) page.

## Features in 1.0

- **Reconnects on its own.** Restart Discord and your activity comes back
  without a Refresh button.
- **Profiles.** Keep several activities and switch between them in one click
  from the tray.
- **Live preview.** Edit fields on the left and see the card update on the
  right, with every field checked as you type.
- **Every Rich Presence field.** Activity type (Playing, Listening, Watching,
  Competing), details and state with links, images by direct URL with captions,
  timer modes, party size and up to two buttons.
- **Tray panel.** Turn the activity on or off, pick a profile, reset the timer
  or hide the activity for a while, without opening the main window.
- **Light on resources.** The main window is closed, not hidden, when you
  minimize to the tray, so only the small core keeps running.
- **Starts with your computer**, updates itself, and speaks English and
  Russian.
- **Imports BushPresence settings**, so moving from 3.x keeps your
  `config.json`.

PresenceDeck talks to Discord only through the official local RPC with your own
application Client ID. It never asks for your Discord token.

## Roadmap

| Version | Planned |
| --- | --- |
| 1.0 | Everything above |
| 1.1 | Global hotkeys, profiles that switch on when an app starts, pause when you are away, rotating text, variables such as `{time}` and `{uptime}` |
| 1.2 | Schedules, sharing a profile by code or `presencedeck://` link, a gallery of community profiles, choice of Discord client (Stable, PTB, Canary), portable mode, command line |

## Building from source

The app is built with [Rust](https://www.rust-lang.org/),
[Tauri 2](https://tauri.app/) and [Svelte](https://svelte.dev/). Build steps
will appear here together with the first version of the code.

## Contributing

Ideas and bug reports are welcome in
[Issues](https://github.com/BushHub/PresenceDeck/issues). Pull requests go into
the `dev` branch; `main` holds released versions only.

## License

PresenceDeck is free software under the [GNU General Public License v3.0](LICENSE).

PresenceDeck is not affiliated with or endorsed by Discord Inc.
