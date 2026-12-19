# PresenceDeck icons

These files are not covered by GPL-3.0: © BUSH, all rights reserved. Forks
use their own icons. See [TRADEMARKS.en.md](../../TRADEMARKS.en.md).

The app icon is a dark keycap whose side is lit green, like a backlit
keyboard. The sign on the key is the Rich Presence picture pair: a large image
and a small round one in its corner, which glows green. Large sizes add a soft
green light under the key. The tray icon is the same key, and the colour of
the lit side and the small image shows the status.

`svg/` holds the sources. Every other file is rendered from them.

## App icon

| File | Use |
| --- | --- |
| `svg/app.svg` | Master, 40 px and up (with the light under the key) |
| `svg/app-small.svg` | Simplified for 32 px and below: bigger sign, thicker lit side, no light |
| `svg/app-macos.svg` | macOS Dock: the key on a dark squircle plate |
| `svg/app-macos-small.svg` | macOS, 32 px and below |
| `ico/app.ico` | Windows: 16, 20, 24, 32, 40, 48, 64, 256 |
| `icns/app.icns` | macOS bundle icon |
| `png/app/app-{size}.png` | Windows and Linux PNGs, 16 to 1024 (no plate) |
| `png/macos/app-macos-{size}.png` | macOS PNGs, 16 to 1024 |

Windows and Linux use the keycap without a plate: the corners stay
transparent so the icon sits cleanly on any taskbar or panel color.

## Tray icon

The status is shown by the colour of the lit side and the small image: `on`
(green), `wait` (yellow), `off` (gray).

| File | Use |
| --- | --- |
| `ico/tray-dark-{status}.ico` | Windows, dark taskbar (light key) |
| `ico/tray-light-{status}.ico` | Windows, light taskbar (dark key) |
| `png/tray/tray-{dark,light}-{status}-{16,20,24,32}.png` | Linux panels and other uses |
| `png/tray-macos/tray-template-{status}.png`, `@2x` | macOS menu bar template image (18 and 36 px) |
| `svg/tray-*.svg` | Sources; `-small` variants are used at 24 px and below |

The macOS menu bar icon is a black template image, so the system tints it for
light and dark menu bars. Status there is shown by the shape of the small
image: filled for `on`, ring with a dot for `wait`, empty ring for `off`.

## Colors

| Role | Hex |
| --- | --- |
| Key face, dark | `#2A2833` |
| Key face edge, dark | `#3B3946` |
| Sign on the dark key, key face on dark taskbars | `#F4F3F7` |
| macOS plate | `#17161C` |
| Light, status on | `#3DDC97` |
| Status wait | `#F5B83D` |
| Status off | `#8E8A99` |
