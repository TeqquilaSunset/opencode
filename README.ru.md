# OpenCode Desktop — корпоративная сборка

> [!IMPORTANT]
> Это репозиторий **корпоративной сборки OpenCode Desktop**: только GUI-клиент без встроенного CLI и
> локального сервера, без проверок обновлений и телеметрии. Каталог моделей не загружается: провайдеры и
> модели — те, что настроены на сервере. Клиент подключается к серверу из `OPENCODE_CORP_SERVER_URL`.
> Настройка подключения, сборка и полный список отличий от upstream — в [CORP.md](CORP.md).

English version: [README.md](README.md)

## Что здесь есть

Только то, что нужно десктоп-клиенту. Пакеты workspace:

| Пакет                   | Что это                                                        |
| ----------------------- | --------------------------------------------------------------- |
| `packages/desktop`      | Оболочка Electron: окна, сетевая политика, упаковка             |
| `packages/app`          | Интерфейс (SolidJS), словари i18n (en, ru)                      |
| `packages/gui-plugins`  | Встроенные GUI-плагины и их гид по SDK                          |
| `packages/session-ui`   | Компоненты интерфейса сессий                                    |
| `packages/ui`           | Общие UI-компоненты и темы                                      |
| `packages/client`       | Типизированный клиент API сервера                               |
| `packages/protocol`     | Схемы протокола                                                 |
| `packages/schema`       | Общие схемы                                                     |
| `packages/plugin`       | SDK плагинов (`@opencode/plugin/gui`)                           |
| `packages/ai`           | Метаданные моделей для SDK плагинов                             |
| `packages/http-recorder`, `packages/httpapi-codegen`, `packages/patchmark`, `packages/util` | Служебные инструменты |

Всё серверное (CLI, локальный сервер, TUI), сайт, SDK и CI upstream удалены: клиент работает только
с развернутым на стороне организации сервером OpenCode.

## Сборка (Windows)

```bash
bun install                                  # в корне монорепо
cd packages/desktop
OPENCODE_CHANNEL=dev bun run build           # бандлы (electron-vite)
OPENCODE_CHANNEL=dev bunx electron-builder --win --x64 --publish never --config electron-builder.config.ts
# → dist/opencode-desktop-win-x64.exe (NSIS)
```

## Проверки

```bash
bun run lint && bun run typecheck            # в корне монорепо
cd packages/app && bun run test:unit
cd packages/desktop && bun test --timeout 30000   # один тест инсталлятора требует PowerShell 7
cd packages/gui-plugins && bun run test
```

Чек-лист релиза, настройки подключения и журнал отличий — в [CORP.md](CORP.md).
