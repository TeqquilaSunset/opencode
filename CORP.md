# OpenCode Desktop — корпоративная сборка (GUI-only)

Клиент **без бэкенда**: в инсталлер не входит CLI (`opencode-cli.exe`), приложение не запускает
локальный сервер. Графический интерфейс подключается к уже развёрнутому OpenCode-серверу.

База: тег `v2.5.0` upstream `anomalyco/opencode`. Каждая версия — свой тег `corp-vX.Y.Z`.

## Что выпилено относительно стока

| Что | Как |
|---|---|
| Бандл CLI (~200 МБ) | не скачивается и не пакуется (`script/build.ts`, `electron-builder.config.ts`), проверки CLI в `afterPack` убраны |
| Локальный сервер (сайдкар) | `src/main/service/background-service.ts` заменён на фиксированный endpoint из env; `sidecar-probe` — no-op; `desktop-cli` возвращает стаб без spawn'а |
| Проверка обновлений | update-feed удалён из конфига electron-builder, updater gui-plugin выпилен (`packages/gui-plugins/src/main.ts`), `app-update.yml` не пишется |
| Родной directory picker | всегда серверный пикер ФС (`packages/app/src/workspaces/selection/`: policy.ts, picker.tsx) — нативный проводник Windows открывал ФС хоста вместо ФС песочницы |
| Sentry | DSN не задаётся при сборке → не инициализируется (код-вызовы остаются, но мертвы без DSN) |
| Telemetry postinstall | скрипты IBM Plex и пр. блокируются `bun` (trustedDependencies) |

Список провайдеров/моделей в GUI определяется **конфигом сервера**, в клиенте дефолтов нет.

## Подключение к бэкенду

Переменные окружения (ставятся на машину через GPO или вручную):

```
OPENCODE_CORP_SERVER_URL=https://opencode.corp.example.com   # обязательно
OPENCODE_CORP_SERVER_PASSWORD=...                            # если сервер с паролем (Basic auth)
```

Адрес можно менять и через UI: «Add server» (URL + пароль) — добавленные серверы сохраняются локально.

## Сборка (Windows)

```bash
bun install                                  # в корне монорепо
cd packages/desktop
OPENCODE_CHANNEL=dev bun run build           # бандлы (electron-vite)
OPENCODE_CHANNEL=dev bunx electron-builder --win --x64 --publish never
# → dist/opencode-desktop-win-x64.exe (NSIS)
```

`OPENCODE_CHANNEL=dev` даёт отдельные appId/имя приложения (`ai.opencode.desktop.dev`) —
ставится рядом со стоковым OpenCode Desktop, ничего не перезатирает. Канал beta/prod не
использовать: у prod общий appId со стоковым апдейтом.

## Обновление на новую версию upstream

1. Склонировать тег `vX.Y.Z` (shallow).
2. Наложить патчи из этого файла (коммит `corp-<X.Y.Z>` в этом репо — образец).
3. Пересобрать, выпустить тег `corp-vX.Y.Z`.
