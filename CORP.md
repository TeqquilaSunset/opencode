# Корпоративная сборка OpenCode Corp

Ветка `corpship-rune` — корпоративный клиент OpenCode Desktop на базе upstream
`anomalyco/opencode`, тег **v2.6.7** (Rust / Rune). В репозитории оставлен только клиент:
`packages/desktop`. Предыдущая линия форка (`corpship-slim`, Electron, v2.5.1) после
переписывания десктопа в upstream (13.12.2026, v2.6.0) не обновляется.

## Замысел

Клиент — только GUI к серверу OpenCode в контуре заказчика. Он не запускает локальный сервер/CLI,
не скачивает движки и обновления и не делает сетевых запросов никуда, кроме настроенного сервера.
Из upstream вырезано всё, что клиенту для этого не нужно (план чистки — `CORP_CLEANUP_PLAN.md`).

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
| Язык интерфейса | английский и русский (`crates/opencode-i18n`, два каталога) |

## Подключение

- `OPENCODE_CORP_SERVER_URL` — адрес сервера, `OPENCODE_CORP_SERVER_PASSWORD` — пароль (Basic,
  пользователь `opencode`). Код: `crates/opencode-kit/src/client.rs` (`corp_server_url`,
  `default_server`, `Server::new`).
- С заданным `OPENCODE_CORP_SERVER_URL` приложение ведёт себя как при `--server`: локальный сервер
  («This computer») не ищется и не запускается (`has_explicit_server`, `sidecar::managed`,
  `local_service::explicit_env_url`), пароль не берётся из `service.json`, сервер помечен как
  удалённый (`remote_files`, `is_local() == false` — в контуре он приходит через туннель на loopback).
- Выбор папки при добавлении проекта — встроенный обзор папок сервера (`/api/fs/list`,
  `features/projects/src/remote_picker`), а не проводник Windows: «нативный диалог или обзор
  сервера» решается по `Server::is_local()`, поэтому корп-сервер на loopback-туннеле показывает
  свои папки. В corp-сборке (`OPENCODE_RUNE_BUILD_CHANNEL=corp` при компиляции, `corp_build()`)
  все `Server::new`/`Server::anonymous` помечены удалёнными (`is_local() == false`), и пикер
  всегда серверный.
- Без переменной: `OPENCODE_SERVER_URL`, затем `http://127.0.0.1:4096`.
- Другие серверы — вручную в «Настройки → Серверы» (URL + пароль). Ввод pairing-ссылки (кода)
  тоже добавляет сервер: origin из ссылки разрешается политикой в момент ввода.

## Сетевой запрет (fail-closed)

`crates/net-trust/src/egress.rs`: список разрешённых origin'ов (`http`/`https`/`ws`/`wss`, хост и порт
буквально). Пополняется в `Server::new` / `Server::anonymous` (opencode-kit) — каждый созданный
сервер (корпоративный, сохранённый, пробный) попадает в список. Проверка до DNS и до соединения:

- `net-trust`: `AgentConnector::connect` (все `build_agent`/`connector_for`) и
  `DualStackResolver::resolve` — весь HTTP через `net-trust`;
- прямые диалеры: SSE (`opencode-kit/src/client/sse/dial.rs`), потоковые ответы
  (`client/streams.rs`), preview-резолвер (`client/preview.rs`), проверка доступности сервера
  (`Server::reachable` в `apps/desktop/src/workspace/servers/mod.rs`), терминал
  (`terminal/src/persistent_pty.rs`);
- `base_config()`: `proxy(None)` (env-прокси не действуют), `max_redirects(0)`.

Отказ: `[corp-egress] blocked by corporate egress policy: ... is not a configured OpenCode server`
в stderr + ошибка вызывающему. Пустой список = запрещено всё (тест
`net_trust::egress::tests::fail_closed_and_exact_origins_only`).

## Что вырезано

Кода перечисленного в дереве больше нет (не «выключено», а удалено):

- **Локальный сервер/CLI:** в упаковке нет `opencode-cli.exe`; код запуска sidecar остался от
  upstream, в корп-режиме он не выполняется.
- **Браузерный стек:** встроенный браузер и его движок (sidecar CEF), `features/browser`,
  `crates/browser-pane`, `crates/browser-extensions`, `crates/authenticode`, `apps/browser-engine`,
  сервисы плагинов `Browser`/`Embeds`/`WebSocket`/`Http`/`Process`/`Office`/`Updater`/`Power`/`Qr`/
  `Askpass`/`Secrets`, `features/mcp-apps`, браузерная диагностика в `export-logs`. Общие
  URL/local-path политики `crates/browser-policy` остались — их используют файлы, терминал, сессии
  и плагины.
- **Обновления:** `features/updater`, `crates/update-delta`, плагин `updater`; `apps/desktop-thin`
  больше не умеет обновлять exe и DLL.
- **Office:** `features/office`, `crates/office-protocol`, `crates/office-preview`,
  `apps/office-engine`, плагин `microsoft-office`, шрифты предпросмотра.
- **Диктовка, Hex, пасхалка:** `hex-client`, `features/dictation`, `egg`.
- **Телеметрия и наружные сервисы:** `crates/otlp-lite`, `opencode-platform::telemetry`,
  `askpass`, `web_fetch` (`Source::Web`), `rune-drive`, `crates/leveldb-ro` и импорт старых
  данных в `opencode-storage`.
- **Браузерная (wasm32) сборка:** `apps/web`, `crates/ureq-web`, `js-sys`/`web-sys`/
  `wasm-bindgen`, весь код под `cfg(target_arch = "wasm32")` и wasm-только модули.
- **Инструменты разработчика:** `perf`/perf-monitor, `stories`/`scenes`, `docs`, `skills`,
  `tools`, `scripts`, `pgo`; локали остальных 62 языков и генератор каталогов (`sync.ts`).
- **UI-мусор:** подсказки (`tips`), ссылки обратной связи, документация и промо, брендинг
  «О программе», идентичность установки upstream.

Контракт плагинов (`crates/opencode-plugin-spec/contract.json`) сокращён до сервисов, которые
клиент ещё хостит; типы, узлы UI и возможности (`capabilities`) удалённых сервисов из него
исключены, сгенерированные файлы (`plugins/opencode.d.ts`, `plugin.schema.json`, Rust-биндинги,
`docs/api.md`) перегенерированы (`cargo run -p opencode-plugin-spec -- --check`).

## Провайдеры

Списки провайдеров, моделей и интеграций клиент ниоткуда не берёт, кроме настроенного сервера
(`/api/provider`, `/api/integration`, `/api/model`): что прислал backend — то и показывается,
клиент ничего не фильтрует. Константы `POPULAR` (`features/connect`, `features/settings`,
`crates/opencode-pickers`) только задают порядок в списке. Убраны лишь промо-ссылки
(`opencode.ai/console`, `chatgpt.com/settings/usage`, ссылка на документацию Claude).

## Ссылки и файлы в интерфейсе

- Ссылку в системном браузере открывает только явный клик пользователя
  (`open_in::open_external` → `browser_policy::is_safe_os_external_url`: `http`/`https` без
  учётных данных в URL, `mailto:` без вложения). Сам клиент по таким адресам не обращается.
- Ссылки, которые показывает агент (в сообщениях, выводе инструментов), и ссылки, которые
  запрашивают плагины, системный браузер не открывают: адрес копируется в буфер, `app`-ссылки
  (`slack:`, `figma:`…) тоже копируются. Маршрутизация — `apps/desktop/src/surfaces/links.rs`.
- Артефакты (`artifact://`) внутри клиента больше не открываются: встроенного браузера нет.

## Что осталось (осознанно)

- Вход в провайдеров (`features/connect`) и MCP-вход: запросы идут через API сервера.
- `features/mcp` — обычные MCP-серверы (`/mcp`, подключение, OAuth sign-in).
- Терминал — PTY на стороне сервера (WebSocket к серверу); локальных шеллов клиент не запускает.
- Плагины: только встроенные (`btw`, `context`, `details`, `file`, `goal`, `media`, `review`,
  `rune-ui`, `sources`, `terminal`, `types`, `usage`); `--plugin-dir`, `plugins-override`,
  `<data>/plugins` и `/api/plugin/gui` не читаются. Сервисы `Plugins`, `Windows` и `Shaders`
  собраны, но плагинам закрыты. Медиа-URL плагинов допускаются только на origin'ы настроенных
  серверов.
- `rune_mcp` — клиентский MCP-хаб (`features/workspace-tools`): инициализируется, окно не
  синхронизирует.
- Флаги командной строки Rune (`tooling`, `keys-overlay`): собственные флаги клиента, включая
  `--version`, приходят через парсер аргументов Rune.
- Механизм `#[rune::split]` и его обёртки `split.rs` остались: на десктопе они и раньше работали
  как синхронный вызов без загрузки «чанков».
- `features/diag` — локальный `.runecap`-захват и просмотрщик, без сети (инструмент поддержки).
- `vendor/libmimalloc-sys` — оставлен для Linux-сборок, в Windows-сборку не входит.
- `crates/terminal/build.rs` при холодном кэше скачивает Zig и исходники Ghostty VT — это время
  сборки, не выполнения (`GHOSTTY_VT_LIB` и `GHOSTTY_VT_CACHE_DIR` позволяют собрать без сети).
- `apps/desktop/assets/fixture.json` — данные демо-режима (`FIXTURE`), в упаковке не используются.
- Предупреждения компилятора: 80 (обычная сборка) / 81 (packaged) в `opencode-desktop` — мёртвый
  код корпоративных заглушек (`sidecar`, `sources_host`, `lifecycle`), не заглушки ради сборки.

## Сборка (Windows x64)

Нужны: Rust из `rust-toolchain.toml` (rustup), MSVC Build Tools + Windows SDK, Git Bash, `python3`
(скрипт сборки SQLite), `tar.exe` Windows (bsdtar, `System32`).

```bash
packages/desktop/corp-build.sh            # артефакты в packages/desktop/dist/
packages/desktop/corp-build.sh <каталог>  # или в указанный каталог
```

Скрипт задаёт идентичность сборки (`OPENCODE_RUNE_VERSION=2.6.7`, канал `corp`, заголовок
`OpenCode Corp`, `ai.opencode.corp`, схема `opencode-corp`, `OPENCODE_RUNE_BUNDLE_ASSETS=1`) и
собирает:

| Файл | Что внутри |
|---|---|
| `OpenCode-Corp-2.6.7-windows-x64.tar.zst` | `opencode-desktop.exe` (обёртка `apps/desktop-thin`), `opencode-desktop.dll` (весь клиент, `opencode_desktop_app.dll`), `i18n/` (русский каталог), `notification-icon.png`, `LICENSE`, `THIRD_PARTY_NOTICES.md` |
| `OpenCode-Corp-2.6.7-windows-x64-setup.exe` | установщик с этим архивом внутри (`opencode-rune-setup [--silent] [--dir <папка>]`) |
| `SHA256SUMS` | контрольные суммы двух файлов |

Архив payload пишет bsdtar Windows (`--format paxr --zstd`): Git Bash подставляет свой GNU `tar`,
который такого формата не знает, поэтому скрипт вызывает `%SYSTEMROOT%\System32\tar.exe` явно.

`THIRD_PARTY_NOTICES.md` собран из файлов лицензий crate'ов, входящих в Windows-сборку (250
сторонних crate'ов, полные тексты 13 лицензий, строки copyright каждого crate'а); вне fenced-блоков
нет ни одной `http(s)://`-ссылки.

`opencode-desktop.exe --version` → `opencode-rune 2.6.7 (corp)`.

## Проверка

Базовое дерево проверок — `14ed5941c`, Windows x64 (`x86_64-pc-windows-msvc`); dev-fast-сборка для
smoke — `f9c949118` (после него менялись только документация, тест `net-trust`, комментарии и примеры).

- `cargo check --profile dev-fast --workspace --all-targets`: 0 ошибок; предупреждения — 80 в
  `opencode-desktop`, 1 в `opencode-kit`, 1 в `session-view`, 2 в `opencode-feature-timeline-extras`
  (до чистки в `opencode-desktop` было 110). В packaged-режиме (`OPENCODE_RUNE_BUNDLE_ASSETS=1` и
  идентичность сборки): 0 ошибок, 81 предупреждение в `opencode-desktop`.
- `cargo run -p opencode-plugin-spec -- --check`: 59 сгенерированных файлов соответствуют
  контракту 1.23.
- `net-trust`: тест `fail_closed_and_exact_origins_only` проходит — пустой список запрещает всё,
  другой порт, схема или хост не проходят, `ws`/`wss` и регистр хоста нормализуются.
- grep внешних URL по коду (`apps`, `crates`, `features`, `plugins` без каталогов локализации):
  оставшиеся `http(s)://` — только комментарии, сборочные зеркала Zig в `crates/terminal/build*.rs`
  (время сборки) и распознаватель ссылок OpenCode Console в тексте ответа сервера
  (`crates/opencode-kit/src/model/go_refusal.rs`). Адресов, по которым клиент ходил бы за каталогом
  провайдеров, нет.
- dev-fast-сборка в packaged-режиме: `opencode-desktop.exe --version` → `opencode-rune 2.6.7 (corp)`.
  Smoke 60 с против фейкового loopback-сервера `127.0.0.1:4899` (`OPENCODE_CORP_SERVER_URL`,
  изолированный `RUNE_DIRS_ROOT`): процесс жив, дерево процессов — один процесс, соединение только
  `127.0.0.1:4899`, посторонних TCP/UDP нет, отказов `[corp-egress]` 0, паник 0, все встроенные
  плагины стартовали и уснули; клиент запросил у сервера только `/api/project`, `/api/session`,
  `/api/session/active`, `/api/info`, `/api/location`, `/api/experimental/job`, `/api/provider`,
  `/api/event`, `/api/model`.
- Релизная сборка `14ed5941c` (`corp-build.sh`, `release-thin`, DLL — 5 мин 08 с): архив
  распакован ридером самого установщика (`tar_zst::unpack_slice` с политикой `apps/installer/src/install.rs`)
  — 7 файлов; DLL из архива побайтно равна собранной; `SHA256SUMS` сходится;
  `opencode-desktop.exe --version` → `opencode-rune 2.6.7 (corp)`; smoke 60 с против того же
  фейкового сервера — те же результаты: один процесс, только `127.0.0.1:4899`, отказов 0, паник 0.
  Сам установщик не запускался: per-user установка меняет реестр и ярлыки на машине.
- Размер: `opencode_desktop_app.dll` 164 МБ (до чистки, `e33a37e31`, — 183 МБ); архив 66,8 МБ,
  установщик 67,9 МБ.
- Правка выбора обзора папок (`860ce1ad7`): `cargo check --profile dev-fast --workspace --all-targets`
  — 0 ошибок, 80 предупреждений в `opencode-desktop`; packaged-режим — 0 ошибок, 81 предупреждение;
  релизная сборка `corp-build.sh` (`release-thin`, 5 мин 43 с) — `SHA256SUMS` сходится, архив
  распакован, `opencode-desktop.exe --version` → `opencode-rune 2.6.7 (corp)`.
