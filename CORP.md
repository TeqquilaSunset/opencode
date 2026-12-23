# Корпоративная сборка OpenCode (Rune)

Ветка `corpship-rune` — корпоративный клиент OpenCode Desktop на базе upstream
`anomalyco/opencode`, тег **v2.6.7** (Rust / Rune). Предыдущая линия форка (`corpship-slim`,
Electron, v2.5.1) после переписывания десктопа в upstream (13.12.2026, v2.6.0) не обновляется.

## Замысел

Клиент — только GUI к серверу OpenCode в контуре заказчика. Он не запускает локальный сервер/CLI,
не скачивает движки и обновления и не делает сетевых запросов никуда, кроме настроенного сервера.
Из upstream вырезано то, что клиенту не нужно.

## Идентичность сборки

| | |
|---|---|
| Название | `OpenCode Corp` |
| Канал | `corp` (`OPENCODE_RUNE_BUILD_CHANNEL=corp`), версия `2.6.7` |
| App id | `ai.opencode.corp` |
| URL-схема | `opencode-corp` |
| Каталоги | `%APPDATA%\rune-opencode-corp`, `%LOCALAPPDATA%\rune-opencode-corp` (`APP_ID` в `apps/desktop/src/workspace/system/dirs.rs`) |
| Установка | per-user, `%LOCALAPPDATA%\Programs\OpenCode Corp` |
| Чужие данные | не импортируются: `dirs::official()` пуст; `win-install` без `with_family` (не «родня» stock-приложению) |

## Подключение

- `OPENCODE_CORP_SERVER_URL` — адрес сервера, `OPENCODE_CORP_SERVER_PASSWORD` — пароль (Basic,
  пользователь `opencode`). Код: `crates/opencode-kit/src/client.rs` (`corp_server_url`,
  `default_server`, `Server::new`).
- С заданным `OPENCODE_CORP_SERVER_URL` приложение ведёт себя как при `--server`: локальный сервер
  («This computer») не ищется и не запускается (`has_explicit_server`, `sidecar::managed`,
  `local_service::explicit_env_url`), пароль не берётся из `service.json`, сервер помечен как
  удалённый (`remote_files`, `is_local() == false` — в корпусе он приходит через туннель на loopback).
- Без переменной: `OPENCODE_SERVER_URL`, затем `http://127.0.0.1:4096`.
- Другие серверы — вручную в «Настройки → Серверы» (URL + пароль), локально, как в upstream.
  Ввод pairing-ссылки (кода) тоже добавляет сервер: origin из ссылки разрешается политикой в момент
  ввода — та же степень доверия, что у «Добавить сервер».

## Сетевой запрет (fail-closed)

`crates/net-trust/src/egress.rs`: список разрешённых origin'ов (`http`/`https`/`ws`/`wss`, хост и порт
буквально). Пополняется в `Server::new` / `Server::anonymous` (opencode-kit) — каждый созданный
сервер (корпоративный, сохранённый, пробный) попадает в список. Проверка до DNS и до соединения:

- `net-trust`: `AgentConnector::connect` (все `build_agent`/`connector_for`, включая ветку
  `DefaultConnector`) и `DualStackResolver::resolve` — весь HTTP через `net-trust`;
- прямые диалеры: SSE (`opencode-kit/src/client/sse/dial.rs`), preview-резолвер
  (`client/preview.rs`), MCP WebSocket и `Server::reachable` (`resolve_url_addrs`), браузерный
  туннель (`client/browser_rpc/tunnel/client.rs`), терминал (`terminal/src/persistent_pty.rs`),
  WebSocket плагинов (`opencode-plugin-runtime/src/websocket/native.rs`), pairing
  (`opencode-kit/src/pairing.rs`);
- `base_config()`: `proxy(None)` (env-прокси не действуют), `max_redirects(0)`; в SSE-диалере выбор
  прокси из env отключён.

Отказ: `[corp-egress] blocked by corporate egress policy: ... is not a configured OpenCode server`
в stderr + ошибка вызывающему. Пустой список = запрещено всё.

## Что вырезано

- **Локальный сервер/CLI:** в упаковке нет `opencode-cli.exe` (сборка без `fetch-cli`), в корп-режиме
  sidecar не запускается.
- **Плагины:** только встроенные в бинарник (embedded); не читаются `--plugin-dir`,
  `plugins-override`, `<data>/plugins`, конфиг-каталог, и не запрашиваются плагины с сервера
  (`/api/plugin/gui` — входы в `plugin_host/runtime/sidecar.rs` выключены). Удалены встроенные
  плагины `browser`, `ssh`, `wsl`, `pairing`, `updater`, `debug`, `microsoft-office` (583 файла).
  Плагинам отказано в сервисах `Http`, `WebSocket`, `Process`, `Askpass`, `Secrets`, `Updater`,
  `Plugins`, `Power`, `Qr`, `Browser`, `Embeds`, `Windows`, `Shaders`, `Office`; медиа-URL плагинов
  (`Video`/`Audio`/`Images.Load`) допускаются только на origin'ы настроенных серверов. Остались `btw`,
  `context`, `details`, `file`, `goal`, `media`, `review`, `rune-ui`, `sources`, `terminal`,
  `types`, `usage`.
- **Обновления:** `updater::init`, `updater::start_if_packaged`, `updater::apply::run_if_asked` не
  вызываются, плагин `updater` удалён; фича зарегистрирована только ради слотов/расписаний.
- **Браузер:** плагин удалён, фоновая загрузка движка (`engine_fetch`) и sweep cookie-импорта
  выключены, источник движка для канала `corp` пуст (`crates/browser-pane/src/source.rs`);
  сервисы `Browser`/`Embeds` плагинам закрыты.
- **Office:** cargo-фича `office` не включена в `apps/desktop-library/Cargo.toml`, плагин
  `microsoft-office` удалён; движок office и шрифты CJK не скачиваются.
- **Диктовка Hex:** проба loopback-эндпоинта Hex идёт через политику (Hex не в списке серверов →
  не опрашивается), Hex клиент не запускает.
- **Прочее:** `rune_mcp` (клиентский MCP-хаб) — `sync_window` no-op; веб-загрузка картинок и
  фавиконок из markdown отключена (`set_media_fetch` → ошибка); число контрибьюторов в «О программе» —
  статическая константа (без `api.github.com`); в меню «Справка» остался только экспорт журналов.
- `perf-monitor` в релизной упаковке выключен.

## Что осталось (осознанно)

- Вход в провайдеров (`features/connect`) и MCP-вход: запросы идут через API сервера; клиент лишь
  открывает в системном браузере URL, который вернул сервер, по нажатию.
- Ссылки в интерфейсе (настройки, «О программе», консоль OpenCode) — открываются в системном браузере
  только по клику; сам клиент по ним не обращается.
- Терминал — PTY на стороне сервера (WebSocket к серверу); локальных шеллов клиент не запускает.
- Телеметрия `opencode-platform::telemetry` — OTLP только на loopback `127.0.0.1:27686` (проба при
  записи спанов; `OPENCODE_RUNE_OTEL=0` выключает); наружу ничего.
- Локальная SQLite и кэши в `%APPDATA%\rune-opencode-corp`.
- Крейты удалённых фич (updater, browser, office, dictation, egg, tips, mcp-apps, rune_mcp,
  hex-client, otlp-lite, ...) пока компилируются; их код не запускается. Чистка дерева — следующий шаг.
  Провайдерские `features/connect`, `free_limit`, `go_limit`, плагин `usage` оставлены.
- `EggFeature`/`TipsFeature`/`DictationFeature`/`McpAppsFeature`/`Browser*` зарегистрированы (их слоты
  читаются другими модулями); их сетевая активность выключена перечисленным выше.

## Сборка (Windows x64, без PowerShell 7)

Нужны: Rust 1.99.1 (rustup, static.rust-lang.org), MSVC Build Tools + Windows SDK, `tar.exe` (bsdtar
с zstd), `python3`, `git`.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export OPENCODE_RUNE_VERSION=2.6.7 OPENCODE_RUNE_BUILD_CHANNEL=corp
export OPENCODE_RUNE_WINDOW_TITLE="OpenCode Corp" OPENCODE_RUNE_BUNDLE_ID="ai.opencode.corp"
export OPENCODE_RUNE_URL_SCHEME="opencode-corp" OPENCODE_RUNE_BUNDLE_ASSETS=1
unset NODE_TLS_REJECT_UNAUTHORIZED
cd packages/desktop
T=x86_64-pc-windows-msvc
cargo build --profile release-thin -p opencode-desktop-library --target $T
cargo build --profile release-thin -p opencode-desktop-thin --target $T
B=target/$T/release-thin
# stage: opencode-desktop.exe (=opencode-desktop-thin.exe), opencode-desktop.dll (=opencode_desktop_app.dll),
#        i18n/, notification-icon.png, LICENSE, THIRD_PARTY_NOTICES.md
tar.exe --format paxr --zstd -cf <out>/OpenCode-Corp-2.6.7-windows-x64.tar.zst -C <stage> -- <entries>
OPENCODE_RUNE_SETUP_PAYLOAD=<path>/OpenCode-Corp-2.6.7-windows-x64.tar.zst \
  cargo build --profile release-thin -p opencode-rune-setup --target $T   # установщик
```

`opencode-desktop.exe --version` → `opencode-rune 2.6.7 (corp)`.

## Проверка (сборка e33a37e31)

- runtime smoke (dev-fast build): стартует против фейкового loopback-сервера, живёт, запросы
  только к нему (`/api/info`, `/api/event` SSE, ...).
- релизная сборка (release-thin), 60 с против фейкового сервера 127.0.0.1:4899: дерево процессов —
  только opencode-desktop.exe; внешних TCP 0; UDP 0; соединения только 127.0.0.1:4899; новых
  имён в DNS-кэше 0. Без сервера (45 с): внешних 0; только попытки 127.0.0.1:4899 и loopback-проба
  OTLP 127.0.0.1:27686; UDP 0.
- `--version` → `opencode-rune 2.6.7 (corp)`. Установщик не запускался.
- независимое ревью диффа: замечания исправлены в e33a37e31 (медиа-URL плагинов, Hex, pairing,
  askpass, порядок расписаний).
