# План чистки корпоративного клиента OpenCode Corp

Дата: 2026-12-24  
Ветка: `corpship-rune`  
База: upstream `anomalyco/opencode` v2.6.7 (Rust/Rune), в репозитории оставлен только `packages/desktop`.

**Статус (2026-12-25): план выполнен, фазы 1–7 закрыты.** Коммиты с `ac2b12473` по `f9c949118`
плюс документирующий коммит после них. Опциональные пункты решены так: `features/diag` и
`vendor/libmimalloc-sys` оставлены (значения по умолчанию), плагин `sources` оставлен, wasm32-сборка
(3.12) удалена отдельной фазой вместе с мёртвыми ключами локалей и остатками `wasm32` в контракте
плагинов. Итоговое состояние, осознанные остатки и результаты проверки — в `CORP.md`.

## Цель

Оставить только GUI-клиент, который подключается к настроенному корпоративному серверу
OpenCode и не делает ничего лишнего:

- нет локального сервера/CLI;
- нет самокнопки обновлений;
- нет встроенного браузера/CEF;
- нет офисных превью и их движков;
- нет диктовки/Hex, пасхалок, промо-подсказок;
- нет телеметрии и публичных web-запросов;
- нет dev-харнессов, storybook, perf-панелей и upstream-документации;
- сетевой периметр — только настроенный сервер (`net-trust`, fail-closed).

## Принцип

Удаляем подсистему целиком, а не только её UI. Если код остаётся в DLL, но не используется —
это всё ещё поверхность атаки, лишний размер и лишние зависимости. Общие библиотеки
(`net-trust`, `browser-policy`, `opencode-runtime`, `opencode-storage`) сохраняем, даже если
в их названии есть «browser»: они используются ядром клиента.

---

## 1. Провайдеры — финальное правило

Клиент **не запрашивает каталог провайдеров из интернета**. Внешних запросов за списком
провайдеров нет: ни `models.dev`, ни `opencode.ai`, ни других источников.

Единственные запросы — к настроенному серверу:

- `GET /api/provider` — провайдеры;
- `GET /api/integration` — способы подключения;
- `GET /api/model` — модели.

Это серверные данные. По правилу: **что прислал backend — то и показываем**. Клиентский
фильтр провайдеров не делаем. Ничего не скрываем и не вырезаем из серверных списков.

Вшитые в клиент `POPULAR`-массивы — это **не запросы и не фильтр**, а только сортировка
популярных провайдеров:

- `features/connect/src/view.rs`
- `features/settings/src/pages/models.rs`
- `crates/opencode-pickers/src/host/models.rs`

Они ничего не скрывают. Оставляем как есть (или, при желании, убираем сортировку и показываем
порядок сервера — это cosmetic, на безопасность не влияет).

Отдельно можно почистить только UI-промо-ссылки, не связанные с серверными данными:
`chatgpt.com/settings/usage`, `opencode.ai/go`, `opencode.ai/console` и подобные. Это не
каталог провайдеров, а внешние ссылки в интерфейсе.

---

## 2. Что оставляем

### Приложения и сборка

- `apps/desktop` — сам клиент;
- `apps/desktop-library` — корпоративная DLL-сборка;
- `apps/desktop-thin` — exe-обёртка;
- `apps/installer` — установщик Windows;
- `crates/win-install` — установка/удаление/иконки/реестр;
- `crates/tar-zst` — payload установщика;
- `crates/net-trust` — fail-closed egress, обязательный корпоративный периметр;
- `crates/harness-log` — открытие ссылок в системном браузере и логирование;
- `crates/browser-policy` — **не удалять целиком**: общие URL/local-path политики для
  `files`, `open-in`, `terminal-surface`, `session-view`, `plugin-runtime`, `harness-log`.
  Чистим только браузерные модули;
- `vendor/libmimalloc-sys` — оставить, если нужны Linux-сборки. Для Windows-only можно
  удалить вместе с `[patch.crates-io]` и vendor-каталогом;
- `LICENSE`, `THIRD_PARTY_NOTICES.md` — юридически обязательны; notices перегенерировать
  после чистки.

### Крейты ядра клиента

`opencode-kit`, `opencode-kernel`, `opencode-ui`, `opencode-runtime`, `opencode-storage`
(без legacy-import), `opencode-i18n` (ru/en), `opencode-plugin-runtime` (без запрещённых
сервисов), `opencode-plugin-spec`, `opencode-servers`, `opencode-search`,
`opencode-pickers`, `opencode-code-view`, `opencode-platform` (без telemetry/askpass/
web_fetch), `project-icon`, `rune-parts`, `session-view`, `terminal`.

### Фичи клиента

`annotations`, `automations`, `cold-pack`, `composer-input`, `connect`, `diag`
(опционально, см. ниже), `export-logs`, `files`, `find`, `history`, `inbox`, `mcp`,
`mentions`, `narrow`, `notifications`, `open-in`, `panels`, `plugin-boot`,
`plugin-dormancy`, `projects`, `restore`, `review`, `session-menu`, `settings`,
`subagents`, `switcher`, `tab-preview`, `terminal-surface`, `tick-cadence`,
`timeline-extras`, `windows`, `workspace-tools`.

`features/mcp` — обычные MCP-серверы (`/mcp`, подключение/отключение, OAuth sign-in),
оставляем. Это не браузерная надстройка.

### Встроенные плагины

`btw`, `context`, `details`, `file`, `goal`, `media`, `review`, `rune-ui`, `sources`
(опционально), `terminal`, `types`, `usage` (если остаётся OpenCode Go).

- `usage` — оставить, раз оставляем OpenCode Go;
- `sources` — вкладка веб-поиска/страниц; если корпоративный сервер не использует
  websearch, можно убрать;
- `types`, `opencode.d.ts`, `plugin.schema.json` — dev-типы для сборки плагинов, не рантайм.

### Опциональные решения

- `features/diag` — локальный `.runecap`-захват, time-travel viewer, motion-log. Не сеть.
  По умолчанию оставить как инструмент поддержки; если корпоративная поддержка не нужна —
  удалить вместе с `apps/desktop/src/shell/diag` и `diag_viewer`, оставив `export-logs`.
- `vendor/libmimalloc-sys` — оставить, пока сборка не объявлена Windows-only.

---

## 3. Что удаляем и зачем

### 3.1. UI-остатки, не нужные корпоративному клиенту

- Feedback-ссылки и `/feedback`:
  `features/settings/src/pages/general.rs`, `apps/desktop/src/shell/view/home/projects.rs`,
  `features/narrow/src/tabs.rs`, `apps/desktop/src/shell/commands/mod.rs`.
- `FEEDBACK_URL` / `BUG_URL` в `apps/desktop/src/shell/menus/app_menu.rs` и импорт в
  `menubar.rs`.
- `TipsFeature` и `features/tips` — промо-подсказки (Chrome Web Store, Hex, Mobile).
- Секция «Updates» в настройках (`updater_fallback.rs`, `dialogs/settings/split.rs`).
- About-страница: ссылки на `opencode.ai`, GitHub-профили, contributors graph,
  Anomaly-кисть/wordmark, статическое число контрибьюторов.
- Ссылки на документацию `opencode.ai` (`appearance.rs`, `console_link.rs`).
- Провайдерские промо-ссылки (`features/connect/*`, `free_limit.rs`, `go_limit/*`,
  `go_refusal.rs`, `console_extensions.rs`) — по желанию, это не каталог провайдеров.
- `THIRD_PARTY_NOTICES.md`: текст лицензий оставить, кликабельные ссылки сделать
  некликабельными или перегенерировать файл.
- Локали: оставить только ru/en (или необходимый набор), убрать 64 языка и `fill/`.
- Мёртвые help-entries `share-feedback` / `report-bug` в `menubar.rs`.

### 3.2. `features/updater` + `crates/update-delta`

**Что делает:** самокнопка клиента на обновления. Проверяет `https://opencode.ai/update`,
скачивает, проверяет подпись, устанавливает и перезапускает приложение. Даёт UI-секцию
«Updates», пункт меню и plugin-сервис `Updater`. `update-delta` — CLI для бинарных дельт
(`ocpatch-v1`/`rnpatch-v1`), release-инструмент, не рантайм.

**Почему удаляем:** клиент не должен обновляться сам. В корпоративном режиме `updater::init()`
не вызывается, но код, UI-заглушка и сервисы остаются скомпилированными.

**Удалить:**
- `features/updater`;
- `crates/update-delta`;
- `apps/desktop/src/surfaces/updater.rs`, `updater_progress.rs`, `web_updater.rs`;
- `apps/desktop/src/plugin_host/services/updater.rs`;
- `apps/desktop/src/dialogs/settings/updater_fallback.rs`;
- `UpdateButton` в `status_toast.rs`;
- ветки `updater.check` в `plugin_host/bridge/commands.rs`;
- `build_version`/`build_channel`/`build_commit` перенести в отдельный `build_info`, потому что
  их используют About, диагностика и `--version`.

### 3.3. Браузерный стек: `features/browser` + `crates/browser-pane` + `crates/browser-extensions` + `apps/browser-engine`

**Что делает:** встроенный браузер на CEF/Chromium. Вкладки внутри приложения, импорт cookies,
расширения, New Tab, браузерный RPC/туннель. Движок скачивается с `opencode.ai` и запускается
отдельным процессом.

**Почему удаляем:** корпоративный клиент — GUI к серверу. Встроенный браузер — отдельная
большая поверхность атаки и лишний сетевой/процессный функционал. В корпоративном режиме движок
не скачивается, но код остаётся в DLL.

**Удалить:**
- `features/browser`;
- `crates/browser-pane`;
- `crates/browser-extensions`;
- `apps/browser-engine`;
- `apps/desktop/src/surfaces/browser*`;
- `apps/desktop/src/plugin_host/native/browser*`;
- `apps/desktop/src/plugin_host/native/embeds*`;
- `apps/desktop/src/plugin_host/services/browser_contract.rs`, `net`, `websocket`,
  `process`, `askpass`, `secrets`, `power`, `qr`, `office`;
- `kernel.rs` browser poll, `lib.rs` browser_pane вызовы, `install.rs` engine-кэш,
  `launch/mod.rs` `engine_fetch`, `dialogs/connect/mod.rs` `on_server_replaced`.

**Важно:** `crates/browser-policy` не удалять целиком. Это общие URL/local-path политики,
а не браузер.

### 3.4. `features/mcp-apps`

**Что делает:** экспериментальные MCP Apps. Когда MCP-сервер возвращает интерактивный UI,
клиент рисует его во встроенной вкладке `browser-pane` через локальный loopback-сервер и
sandboxed iframe.

**Почему удаляем:** это надстройка над браузером. Без `browser-pane` она не работает. Это не
то же самое, что `features/mcp`.

**Удалить:** `features/mcp-apps`, `apps/desktop/src/surfaces/mcp_apps`, `McpAppsFeature`,
зависимость `opencode-feature-mcp-apps`.

**Оставить:** `features/mcp` — обычные MCP-серверы, `/mcp`, подключение/отключение,
OAuth sign-in. Работает через сервер и не требует браузера.

### 3.5. Office: `features/office` + `crates/office-protocol` + `crates/office-preview` + `apps/office-engine`

**Что делает:** предпросмотр Word/Excel/PowerPoint. Скачивает отдельный office-engine, рисует
документ, подгружает CJK-шрифты с `raw.githubusercontent.com`.

**Почему удаляем:** корпоративный клиент работает с сервером; офисные превью — отдельный движок
и лишние сетевые зависимости. В корпоративной сборке фича `office` и так выключена, но код и
workspace-члены остаются.

**Удалить:** `features/office`, `crates/office-protocol`, `crates/office-preview`,
`apps/office-engine`, `apps/desktop/src/surfaces/office.rs`,
`plugin_host/services/office.rs`, `ui/office_nodes.rs`, `ReapOffice` в lifecycle,
`office` feature.

### 3.6. `crates/authenticode`

**Что делает:** проверка Windows Authenticode-подписей скачанных движков (браузер, office,
updater).

**Почему удаляем:** используется только этими подсистемами. После их удаления крейт
становится мёртвым.

**Удалить:** `crates/authenticode`, зависимости из `browser-pane`, `features/office`,
`features/updater`.

### 3.7. `crates/leveldb-ro`

**Что делает:** read-only парсер LevelDB. Используется `browser-pane` (cookies/local storage)
и `opencode-storage` (импорт старых данных OpenCode Desktop).

**Почему удаляем:** браузер удаляем; импорт чужих/старых данных корпоративной сборке не нужен
(`dirs::official()` пуст).

**Удалить:** после удаления `browser-pane` и legacy-import в `opencode-storage` — крейт
целиком, `crates/opencode-storage/src/native/seed/leveldb.rs`, зависимость `leveldb-ro`.

### 3.8. `crates/otlp-lite` + `opencode-platform/src/telemetry.rs`

**Что делает:** локальная телеметрия. Пишет OTLP-спаны (launch, session open, stream latency)
на `127.0.0.1:27686`, если там что-то слушает. Наружу не ходит. В спанах только
ids/counts/sizes, без текста.

**Почему удаляем:** для корпоративного клиента это debugging-инструмент, а не функциональность.
Чем меньше кода и фоновых потоков, тем лучше.

**Удалить:** `crates/otlp-lite`, `opencode-platform/src/telemetry.rs`, все вызовы
`telemetry::` в desktop/features (или временно заменить no-op, потом удалить).

### 3.9. `opencode-platform/src/askpass.rs`

**Что делает:** plugin-сервис для запроса паролей/credential у child-процессов (SSH/git).
Плагины `ssh`/`pairing` удалены, сервис запрещён.

**Почему удаляем:** мёртвый код. В корпоративном клиенте нет SSH-плагинов и askpass-хелпера.

**Удалить:** `crates/opencode-platform/src/askpass.rs`,
`apps/desktop/src/plugin_host/services/askpass.rs`, ветку `Askpass` в `services/mod.rs`.

### 3.10. `opencode-platform/src/web_fetch.rs`

**Что делает:** HTTP-клиент для публичного интернета: картинки/favicons из markdown,
`Images.Load` для плагинов. Имеет защиту «только публичные IP» и ходит через `net-trust`,
поэтому в корпоративном режиме внешние запросы блокируются.

**Почему удаляем:** корпоративный клиент не должен тянуть картинки из интернета. Серверные и
локальные изображения идут другими путями (`Source::Server`, `Source::File`,
`Source::WorkspaceFile`).

**Удалить:** `web_fetch.rs`, `Source::Web` в
`opencode-plugin-runtime/src/images/load.rs`, зависимость `browser-policy` из
`opencode-platform` (если останется только web_fetch), соответствующие ветки в
`services/images.rs`/`video.rs`.

### 3.11. `crates/rune-drive`

**Что делает:** headless-харнесс для автотестов/UI-автоматизации (`OPENCODE_DRIVE`):
запускает приложение без окна, отдаёт endpoint, позволяет скрипту кликать, читать дерево
элементов, снимать пиксели.

**Почему удаляем:** тестовый инструмент, не часть клиента.

**Удалить:** `crates/rune-drive`, `apps/desktop/src/workspace/lifecycle/launch/drive.rs`,
вызовы `launch::drive` в `lib.rs`, `onboarding.rs`, `boot/evict.rs`, `boot/prewarm.rs`.

### 3.12. `crates/ureq-web` + `apps/web` + wasm-зависимости

**Что делает:** браузерная/WASM-сборка приложения (`opencode-web`): тот же клиент, но в
браузере через WebGPU/fetch. `ureq-web` — замена `ureq` на browser `fetch`;
`js-sys`/`web-sys`/`wasm-bindgen` — браузерные API.

**Почему удаляем:** корпоративная сборка — Windows desktop. Web-версия в поставку не входит.

**Удалить:** `apps/web`, `crates/ureq-web`, wasm-зависимости из `apps/desktop` (`js-sys`,
`web-sys`, `wasm-bindgen`, `wasm-bindgen-futures`, `rqrr`, `getrandom/wasm_js`) — поэтапно,
с удалением `#[cfg(target_arch = "wasm32")]` кода. Это большая чистка, можно сделать
отдельной фазой.

### 3.13. `features/diag` — опционально

**Что делает:** диагностический захват `.runecap`, offline time-travel viewer, motion-log.
Полезно для поддержки и разбора проблем. Не сеть.

**Решение:** по умолчанию оставить `features/export-logs` (экспорт журналов), а
`features/diag` — по желанию. Если корпоративная поддержка не нужна — удалить вместе с
`apps/desktop/src/shell/diag` и `diag_viewer`.

### 3.14. `perf` / `perf-monitor`

**Что делает:** live GPU performance monitor, trace export, PGO-профили.

**Почему удаляем:** dev/diagnostic. В корпоративной сборке `perf-monitor` и так выключен, но
исходники и feature остаются.

**Удалить:** `apps/desktop/src/shell/perf`, `perf-monitor` feature, `rune-perf-monitor`
зависимости, `apps/desktop/pgo`.

### 3.15. `stories` / `scenes`

**Что делает:** storybook/dev-сцены для скриншотов и ручной проверки UI. В release-сборке
feature `stories` выключен, но исходники лежат в дереве.

**Почему удаляем:** dev-инструмент, не клиент.

**Удалить:** `apps/desktop/src/stories`, `scenes`, `dialogs/connect/scenes.rs`,
`link_tip_stories.rs`, `stories` feature, `opencode-feature-automations/stories`.

### 3.16. Dev-окружение и документация

**Что делает:** upstream-инструменты и документы: `perf/`, `docs/`, `skills/`, `tools/`,
`scripts/`, `apps/desktop/pgo`, `apps/desktop/tools`, `apps/desktop/scripts`, `AGENTS.md`,
`CLAUDE.md`, `ARCHITECTURE.md`, `SECURITY.md`, upstream README.

**Почему удаляем:** не участвуют в работе клиента. Для сборки достаточно минимального набора.

**Удалить:** всё, кроме `LICENSE`, `THIRD_PARTY_NOTICES.md` (перегенерировать), `CORP.md`
(обновить), минимального build-скрипта (если понадобится) и `scripts/guardrails` (можно
переработать под проверку внешних URL).

### 3.17. `vendor/libmimalloc-sys`

**Что делает:** аллокатор mimalloc для Linux/Unix. На Windows используется системный аллокатор,
на macOS — системный.

**Решение:** оставить, если нужны Linux-сборки. Если корпоративная сборка строго Windows-only —
убрать вместе с `[patch.crates-io]` и vendor-каталогом.

### 3.18. Метаданные и брендинг

- `crates/win-install/src/product.rs`: `PUBLISHER`, `HOMEPAGE` (`https://opencode.ai`),
  `FAMILY`;
- `apps/desktop/assets/windows/app.manifest`: `Anomaly.OpenCodeRune`;
- `apps/installer/setup.manifest`: `Anomaly.OpenCodeRune.Setup`;
- `crates/authenticode/src/lib.rs`: `LEGACY_PUBLISHER` Anomaly (крейт удаляется);
- `features/updater/src/windows.rs`: `EXPECTED_PUBLISHER` Anomaly (удаляется);
- `crates/net-trust/src/sidecar/mod.rs`: publisher Anomaly в sidecar trust;
- `crates/browser-pane/src/source.rs`: publisher Anomaly (крейт удаляется);
- `apps/desktop/update-requirement.txt`: macOS-требование Anomaly;
- `THIRD_PARTY_NOTICES.md`: перегенерировать под итоговый набор зависимостей.

---

## 4. Порядок работ

### Фаза 1 — UI и метаданные (низкий риск)

- убрать feedback/tips/updates-заглушку;
- почистить About и ссылки;
- привести `win-install`/манифесты к корпоративной идентичности;
- проверить сборку.

### Фаза 2 — листовые фичи

- dictation + `hex-client`;
- egg;
- office;
- updater + `update-delta` (вынести `build_info`);
- mcp-apps.

### Фаза 3 — браузерный стек

- удалить browser/CEF/embeds/browser plugin services;
- почистить `export-logs` от `browser-pane`;
- удалить `authenticode`;
- `browser-policy` оставить общим, почистить браузерные модули;
- проверить `files`/`open-in`/`terminal`/`session`.

### Фаза 4 — платформенные остатки

- telemetry/`otlp-lite`;
- askpass;
- `web_fetch` + `Source::Web`;
- rune-drive;
- `leveldb-ro` + legacy-import.

### Фаза 5 — dev-дерево

- `apps/web`, `apps/browser-engine`, `apps/office-engine`, `crates/office-preview`;
- `perf/docs/skills/tools/scripts/stories/pgo`;
- локали ru/en;
- перегенерировать notices.

### Фаза 6 — провайдеры

- ничего не фильтровать;
- проверить, что нигде нет внешних запросов за каталогом провайдеров;
- при желании убрать только промо-ссылки (`chatgpt.com`, `opencode.ai/go`,
  `opencode.ai/console`) как UI-мусор, не затрагивая серверные списки.

### Фаза 7 — проверка

- корпоративная сборка `opencode-desktop-library` + `-thin`;
- `--version` → корпоративная версия/канал;
- smoke против loopback-сервера;
- grep по внешним URL/строкам;
- `net-trust` по-прежнему fail-closed;
- обновить `CORP.md`.

---

## 5. Что точно не трогаем

- `features/mcp` — обычные MCP-серверы.
- `browser-policy` — общие URL/local-path политики, не браузер.
- `net-trust` — корпоративный периметр.
- `export-logs` — экспорт журналов (после чистки browser/updater-диагностики).
- `opencode-runtime` — ядро state-machine клиента.
- `opencode-storage` — локальная SQLite (после удаления legacy-import).
- `LICENSE`, `THIRD_PARTY_NOTICES.md`.
- Серверные данные провайдеров: что прислал backend — то и показываем.

---

## 6. Риски и особые случаи

- **`mcp-apps` завязан на `browser-pane`**: его нельзя оставить при удалении браузера. Либо
  удаляем, либо переписываем на серверный UI.
- **`export-logs` завязан на `browser-pane`**: при удалении браузера нужно вычистить
  диагностику движка.
- **`browser-policy` общий**: нельзя удалять целиком, его используют файлы, терминал, сессии
  и плагины.
- **`opencode-storage` legacy-import**: перед удалением `leveldb-ro` убедиться, что
  корпоративной сборке не нужен импорт старых данных. По `CORP.md` чужие данные не
  импортируются, значит можно убирать.
- **`apps/desktop` default features содержат `office`, `stories`, `perf-monitor`**: если
  кто-то соберёт `cargo build -p opencode-desktop`, получит не корпоративную конфигурацию.
  Нужно поменять дефолты на `["embed-plugins", "knobs"]`.
- **Внешние git-зависимости `anomalyco/rune` и `psychoscript` остаются**: это отдельный
  аудит/вендоринг. Код Rune не входит в репозиторий.
- **Build-time скачивания Ghostty/Zig остаются**: это отдельная задача офлайн-сборки.
