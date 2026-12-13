<p align="center">
  <a href="README.md"><img src="https://img.shields.io/badge/English-4A4754?style=for-the-badge" alt="English"></a>
  <a href="README.ru.md"><img src="https://img.shields.io/badge/%D0%A0%D1%83%D1%81%D1%81%D0%BA%D0%B8%D0%B9-1E9E5A?style=for-the-badge" alt="Русский"></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-ru-dark.png">
    <img src=".github/assets/banner-ru-light.png" alt="PresenceDeck: конструктор активности Discord" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2A2833?style=flat-square" alt="Лицензия GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2A2833?style=flat-square" alt="Windows, macOS, Linux">
  <a href="https://discord.gg/ebush"><img src="https://img.shields.io/badge/Discord-BUSH-2A2833?style=flat-square&logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://t.me/bushsquad"><img src="https://img.shields.io/badge/Telegram-bushsquad-2A2833?style=flat-square&logo=telegram&logoColor=white" alt="Telegram"></a>
</p>

Программа, в которой вы собираете свою активность в Discord: текст,
картинки, таймер и кнопки. Держите несколько профилей, смотрите превью в
редакторе и переключайтесь в приложении или из трея. Раньше называлась
**BushPresence**.

> [!NOTE]
> Версия 1.0 в разработке. Старый BushPresence 3.6.9 для Windows лежит в
> [Releases](https://github.com/BushHub/PresenceDeck/releases/tag/v.3.6.9).

## Возможности

- Работает сразу, без Developer Portal: картинка из встроенного набора, по ссылке (GIF тоже) или без картинки
- Профили и переключение в один клик из трея
- Живое превью карточки во время правки
- Все поля Rich Presence: тип активности, картинки по ссылке, таймер, группа, кнопки
- Само переподключается к Discord
- Мало памяти: в трее работает только маленькое ядро
- Автозапуск, автообновление, русский и английский
- Импорт настроек BushPresence 3.x

Своё приложение Discord нужно только для своей иконки и загруженных картинок.
Помощник сам подхватит Client ID и подготовит картинки.
PresenceDeck работает через официальный локальный RPC и никогда не
запрашивает токен Discord.

## Планы

- **1.1:** горячие клавиши, профили под запущенные программы, режим «отошёл», ротация текста, переменные
- **1.2:** расписание, обмен профилями, галерея сообщества, Discord PTB и Canary, портативная версия, командная строка

## Участие

Идеи и ошибки пишите в [Issues](https://github.com/BushHub/PresenceDeck/issues).
Pull request'ы направляйте в `dev`.

## Лицензия

[GPL-3.0](LICENSE). Проект не связан с Discord Inc.
