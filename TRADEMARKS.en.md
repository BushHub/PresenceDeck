# PresenceDeck name and logo

[Русский](TRADEMARKS.md)

PresenceDeck's code is open under the [GPL-3.0](LICENSE) license: you can
study, change and share it. The name and logo are not part of that license.
They belong to BUSH and mark only the official version, so that users know
where the app comes from and don't mistake other builds for it.

This is an additional term under section 7(e) of GPL-3.0: the license grants
no rights to the project's name and marks.

## What is protected

- The name **PresenceDeck** and names close to it: Presence Deck,
  PresenceDeck Pro, PresenceDek and the like.
- The app and tray icons: the [`branding/`](branding/) folder.
- Project banners and images: [`.github/assets/`](.github/assets/), the site's
  icons and images (`site/favicon.*`, `site/apple-touch-icon.png`, `site/assets/`).
- The "PresenceDeck" Discord application whose Client ID is built into the app.

The files listed above are not distributed under GPL-3.0: © BUSH, all rights
reserved, except for the uses below.

## Allowed without asking

- Writing about PresenceDeck, making reviews, videos and guides, and showing
  screenshots and the icon when you talk about the app.
- Linking to this repository and sharing unmodified official installers from
  [Releases](https://github.com/BushHub/PresenceDeck/releases).
- Sending pull requests to this repository.
- Forking, changing the code and sharing it under GPL-3.0 with your own name
  and icon.
- Saying "based on PresenceDeck" or "a fork of PresenceDeck" in your version's
  description, as long as its name and look are not close to ours.

## Not allowed without written permission

- Calling a modified version PresenceDeck or a name close to it: in the name of
  the app, installer, repository, site, channel or Discord application.
- Using our icon, banners or images that look like them in your version, on its
  site or in app catalogs.
- Building the PresenceDeck Client ID into your version: create your own
  Discord application.
- Presenting yourself as BUSH or as the official project, or selling the app
  under our name.

## If you make your own version

Before you publish it, replace:

1. The name: `productName` and `identifier` in `src-tauri/tauri.conf.json`, the
   package name in `package.json` and `src-tauri/Cargo.toml`, the name in
   `locales/`.
2. The icons: everything taken from `branding/`, with your own.
3. The built-in Client ID, with your own Discord application.
4. Links to releases, updates, the site and the BUSH community, with your own.

## Contact

Want to use the name or icon some other way, or found a copy that poses as
PresenceDeck? Write in [Issues](https://github.com/BushHub/PresenceDeck/issues)
or on the [BUSH Discord server](https://discord.gg/ebush). Permission counts
only when it is given in writing.
