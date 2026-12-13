<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-ru-dark.png">
    <img src=".github/assets/banner-ru-light.png" alt="PresenceDeck: своя активность в Discord с профилями, живым превью и управлением из трея" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2A2833?style=flat-square" alt="Лицензия: GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2A2833?style=flat-square" alt="Платформы: Windows, macOS, Linux">
  <img src="https://img.shields.io/badge/status-1.0%20in%20development-F5B83D?style=flat-square" alt="Статус: 1.0 в разработке">
  <a href="https://discord.gg/pGXSVaAWxs"><img src="https://img.shields.io/badge/community-Discord-2A2833?style=flat-square" alt="Сообщество в Discord"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Русский</b>
</p>

PresenceDeck ставит в профиль Discord свою активность: ваш текст, картинки,
таймер и кнопки. Можно держать несколько профилей, заранее видеть, как будет
выглядеть карточка, и переключать всё из небольшой панели у трея.

Раньше приложение называлось **BushPresence**. Версия 1.0 полностью
переписана на Rust и Tauri: маленький установщик, мало памяти в трее и одно
приложение для Windows, macOS и Linux.

> [!NOTE]
> PresenceDeck 1.0 в разработке, готовой сборки пока нет. Последняя версия
> старого приложения, BushPresence 3.6.9 для Windows, по-прежнему доступна на
> странице [Releases](https://github.com/BushHub/PresenceDeck/releases/tag/v.3.6.9).

## Что будет в 1.0

- **Само переподключается.** Перезапустили Discord, и активность вернулась
  без кнопки Refresh.
- **Профили.** Несколько активностей и переключение в один клик из трея.
- **Живое превью.** Слева правите поля, справа сразу видите карточку, а
  ошибки подсвечиваются прямо при вводе.
- **Все поля Rich Presence.** Тип активности (Играет, Слушает, Смотрит,
  Соревнуется), details и state со ссылками, картинки по прямой ссылке с
  подписями, режимы таймера, размер группы и до двух кнопок.
- **Панель у трея.** Включить или выключить активность, выбрать профиль,
  сбросить таймер или скрыть активность на время, не открывая главное окно.
- **Бережёт ресурсы.** При сворачивании в трей главное окно закрывается, а не
  прячется, и работает только маленькое ядро.
- **Запускается вместе с компьютером**, обновляется само, говорит по-русски и
  по-английски.
- **Импорт настроек BushPresence**: при переходе с 3.x ваш `config.json` не
  потеряется.

PresenceDeck работает с Discord только через официальный локальный RPC и
Client ID вашего приложения. Токен Discord он никогда не запрашивает.

## Планы

| Версия | Что войдёт |
| --- | --- |
| 1.0 | Всё, что перечислено выше |
| 1.1 | Глобальные горячие клавиши, профили, которые включаются при запуске программы, пауза, когда вы отошли, ротация текста, переменные вроде `{time}` и `{uptime}` |
| 1.2 | Расписание, обмен профилем по коду или ссылке `presencedeck://`, галерея профилей сообщества, выбор клиента Discord (Stable, PTB, Canary), портативная версия, командная строка |

## Сборка из исходников

Приложение пишется на [Rust](https://www.rust-lang.org/),
[Tauri 2](https://tauri.app/) и [Svelte](https://svelte.dev/). Инструкция по
сборке появится здесь вместе с первой версией кода.

## Участие

Идеи и сообщения об ошибках ждём в
[Issues](https://github.com/BushHub/PresenceDeck/issues). Pull request'ы
направляйте в ветку `dev`, в `main` попадают только выпущенные версии.

## Лицензия

PresenceDeck распространяется свободно по лицензии
[GNU General Public License v3.0](LICENSE).

PresenceDeck не связан с Discord Inc. и не одобрен ею.
