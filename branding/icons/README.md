# PresenceDeck icons

These files are not covered by GPL-3.0: © BUSH, all rights reserved. Forks
use their own icons. See [TRADEMARKS.en.md](../../TRADEMARKS.en.md).

The app icon is a light keycap with an activity card on its face: an image
square, two text lines and a status LED. The tray icon is a solid keycap
silhouette with cut-outs and a round status badge in the bottom-right corner.

`svg/` holds the sources. Every other file is rendered from them.

## App icon

| File | Use |
| --- | --- |
| `svg/app.svg` | Master, 48 px and up |
| `svg/app-small.svg` | Simplified for 24 px and below (no text lines) |
| `svg/app-macos.svg` | macOS Dock: keycap on a dark squircle plate |
| `svg/app-macos-small.svg` | macOS, 32 px and below |
| `ico/app.ico` | Windows: 16, 20, 24, 32, 40, 48, 64, 256 |
| `icns/app.icns` | macOS bundle icon |
| `png/app/app-{size}.png` | Windows and Linux PNGs, 16 to 1024 (no plate) |
| `png/macos/app-macos-{size}.png` | macOS PNGs, 16 to 1024 |

Windows and Linux use the keycap without a plate: the corners stay
transparent so the icon sits cleanly on any taskbar or panel color.

## Tray icon

The status is shown by the badge: `on` (green), `wait` (yellow), `off`
(empty gray ring).

| File | Use |
| --- | --- |
| `ico/tray-dark-{status}.ico` | Windows, dark taskbar (white keycap) |
| `ico/tray-light-{status}.ico` | Windows, light taskbar (gray keycap) |
| `png/tray/tray-{dark,light}-{status}-{16,20,24,32}.png` | Linux panels and other uses |
| `png/tray-macos/tray-template-{status}.png`, `@2x` | macOS menu bar template image (18 and 36 px) |
| `svg/tray-*.svg` | Sources; `-small` variants are used at 24 px and below |

The macOS menu bar icon is a black template image, so the system tints it for
light and dark menu bars. Status there is shown by the badge shape: filled for
`on`, ring with a dot for `wait`, empty ring for `off`.

## Colors

| Role | Hex |
| --- | --- |
| Keycap face | `#F4F3F7` |
| Keycap side | `#4A4754` |
| Outline, card details, macOS plate | `#2A2833` |
| Tray keycap on dark themes | `#FFFFFF` |
| Tray keycap on light themes | `#3A3A40` |
| Status on | `#3DDC97` |
| Status wait | `#F5B83D` |
| Status off | `#8E8A99` |
