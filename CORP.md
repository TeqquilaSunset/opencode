# OpenCode Desktop — корпоративная сборка (GUI-only)

Клиент **без бэкенда**: в инсталлер не входит CLI (`opencode-cli.exe`), приложение не запускает
локальный сервер. Графический интерфейс подключается к уже развёрнутому OpenCode-серверу.

База: тег `v2.5.0` upstream `anomalyco/opencode`. Каждая версия — свой тег `corp-vX.Y.Z`.
Сборка проверена на Windows 10 x64; macOS, Linux и arm64 не собирались и не проверялись.

## Подключение к бэкенду

Переменные окружения (ставятся на машину через GPO или вручную):

```
OPENCODE_CORP_SERVER_URL=https://opencode.corp.example.com   # обязательно
OPENCODE_CORP_SERVER_PASSWORD=...                            # пароль сервера (Basic auth)
```

- Сервер всегда требует Basic auth: `opencode serve` без `OPENCODE_SERVER_PASSWORD` (или с пустым)
  генерирует случайный пароль и печатает его в свой лог. Задайте на сервере `OPENCODE_SERVER_PASSWORD`,
  а на клиентах — то же значение в `OPENCODE_CORP_SERVER_PASSWORD`.
- Basic auth не шифрует пароль: он уходит в заголовке `Authorization` как есть. Вне loopback
  используйте `https://`.
- От адреса используется только origin: сервер должен быть доступен в корне хоста, адрес вида
  `https://host/opencode` не поддерживается.
- Пароль знает только главный процесс: он подставляет `Authorization` в запросы интерфейса к адресу
  сервера, в рендерер пароль не попадает.
- Другие серверы добавляются через UI («Добавить сервер»: URL + пароль) и хранятся локально.

Что видит пользователь при ошибке подключения:

| Ситуация | Экран |
|---|---|
| `OPENCODE_CORP_SERVER_URL` не задан или не URL | страница ошибки «Не удалось подключиться к серверу OpenCode», в сеть клиент не обращается |
| неверный пароль | «Выполнен выход с этого сервера» (исправляется только переменной окружения и перезапуском) |
| сервер недоступен | «Сервер недоступен», кнопка «Повторить» |

## Что выпилено относительно стока

| Что | Как |
|---|---|
| Бандл CLI (~200 МБ) | не скачивается и не пакуется (`script/build.ts`, `electron-builder.config.ts`), проверки CLI в `afterPack` убраны |
| Локальный сервер (сайдкар) | `src/main/service/background-service.ts` заменён на фиксированный endpoint из env; `sidecar-probe` — no-op; `desktop-cli` — стаб без `child_process` |
| Работа в фоне после выхода | `keep-running.ts` всегда `false`, настройка и пункт поиска по ней убраны |
| Первый запуск | `src/main/lifecycle/onboarding.ts` не создаёт `Documents/<Default Project>`: папка на машине клиента серверу не видна. Открывается Home, проект добавляется через ФС сервера |
| Проверка обновлений | update-feed удалён из `electron-builder.config.ts`; updater-плагин выпилен из `packages/gui-plugins/src/main.ts` и `renderer.ts`; на странице ошибки нет кнопок обновления; `app-update.yml` не пишется |
| Плагины, рассчитанные на локальный CLI | `pairing`, `ssh`, `wsl` убраны из встроенных (`packages/gui-plugins/src/main.ts`, `renderer.ts`) |
| Sentry | удалён целиком: граница ошибок (`app/src/app.tsx`), страница ошибки (`shell/errors/error.tsx`), старт рендерера (`desktop/src/renderer/startup/sentry.ts`) |
| GitHub API | счётчик контрибьюторов в «О нас» — константа (`settings/about/contributors.ts`); `gui-plugins/src/browser/github-pr.ts` — стаб без запросов |
| Сервисы opencode.ai и Google | аватар проекта без `opencode.ai/favicon.svg` (`ui/src/data-display/project-avatar`), иконка уведомления локальная, фавиконки ссылок в markdown не запрашиваются у `google.com/s2/favicons` (`session-ui/src/components/markdown.tsx`) |
| «Свой сервер = этот компьютер» | `ServerConnection.local` в `app/src/runtime/server/registry.tsx` всегда `false`: ни одно соединение не считается локальным. Выбор папки — всегда браузер ФС сервера, вложения загружаются на сервер, «Показать в папке» недоступно. `workspaces/selection/policy.ts` и `picker.tsx` — как в стоке |
| Подпись сервера | настроенный сервер зовётся своим hostname (из `/api/info`) или адресом, без «Этот компьютер» (`registry.tsx`, `desktop/src/main/plugin/host.ts`) |
| Авторизация удалённого сервера | фильтр `webRequest` в `desktop/src/main/windows/security.ts` охватывает все `http(s)`, а не только loopback: со стоковым фильтром сервер с паролем отвечал 401 |
| Страница ошибки | называет сервер, а не «локальный сервер»: `error.page.description.localServerStartup` переписан в `en` и `ru`; без кнопок «Report» и обновления и без ссылки на Discord (`app/src/shell/errors/error.tsx`) |
| Telemetry postinstall | скрипты IBM Plex и пр. блокируются `bun` (trustedDependencies) |
| Документация | заметка о corp-сборке в начале `README.md` и `packages/desktop/README.md`; раздел о форке в начале `AGENTS.md`; полный список отличий — в этом файле |

Пути в таблице, не начинающиеся с имени пакета, — внутри `packages/desktop/`.

`ServerConnection.own` (там же, в `registry.tsx`) отличает настроенный сервер и его же адрес, добавленный
вручную: это один сервер, и его сессии склеиваются в списке недавних.

Список провайдеров/моделей в GUI определяется **конфигом сервера**, в клиенте дефолтов нет.

## Сборка (Windows)

```bash
bun install                                  # в корне монорепо
cd packages/desktop
OPENCODE_CHANNEL=dev bun run build           # бандлы (electron-vite)
OPENCODE_CHANNEL=dev bunx electron-builder --win --x64 --publish never --config electron-builder.config.ts
# → dist/opencode-desktop-win-x64.exe (NSIS)
```

`--config` обязателен: без него electron-builder не находит `electron-builder.config.ts` и собирает
приложение с дефолтной конфигурацией (другой appId, имя и значок).

`OPENCODE_CHANNEL=dev` даёт отдельные appId/имя приложения (`ai.opencode.desktop.dev`) — ставится рядом
со стоковым OpenCode Desktop, данные не пересекаются. Канал beta/prod не использовать: у prod общий appId
со стоковым.

Упакованная сборка channel dev всегда использует `%APPDATA%\ai.opencode.desktop.dev`: `APPDATA`,
`OPENCODE_DESKTOP_USER_DATA` и `--user-data-dir` она игнорирует, порт удалённой отладки не открывает.
Поэтому запуск упакованной сборки для проверки идёт в рабочий профиль.

## Проверка сборки

- в `dist/win-unpacked/resources` нет `opencode-cli*` и `app-update.yml`;
- в `out/main` нет `opencode.ai/update`, `registry.npmjs.org`, `raw.githubusercontent.com`;
- в `out/renderer` нет `api.github.com`, `s2/favicons`, `captureException`.

## Тесты

```bash
cd packages/app && bun run test:unit                  # флаги --conditions=browser и preload обязательны
cd packages/desktop && bun test --timeout 30000       # один тест требует pwsh (PowerShell 7)
cd packages/gui-plugins && bun run test
```

`bun run lint` в корне сверяет примеры в `packages/gui-plugins/README.md` с исходниками: после правки
списков `builtins` в `main.ts` и `renderer.ts` обновите оба блока в README вместе с комментариями над ними.

## Репозиторий

Форк `TeqquilaSunset/opencode-desktop-corp` (приватный), база — upstream `anomalyco/opencode`.

| Ссылка | Что там |
|---|---|
| remote `corp` | форк, сюда пушат |
| remote `origin` | upstream `anomalyco/opencode`, только для чтения |
| ветка `corpship` | рабочая: в ней все изменения форка |
| ветка `corp-v2.5.0` | историческая, не обновляется; на GitHub сейчас ветка по умолчанию |
| тег `corp-vX.Y.Z` | коммит, с которого собран релиз `corp-vX.Y.Z` |

- `gh` без `--repo` в этом клоне выбирает `origin`, то есть upstream. Всегда указывайте
  `--repo TeqquilaSunset/opencode-desktop-corp`.
- Ветка и тег `corp-v2.5.0` называются одинаково, и git пишет «refname is ambiguous». В командах пишите
  `refs/tags/corp-v2.5.0` и `refs/heads/corp-v2.5.0`.
- Push в `corpship` и публикация релиза не запускают ни один workflow. По расписанию в форке работают
  upstream-ские workflow триажа и релиза: они привязаны к ветке по умолчанию.

## Релиз

1. Убедиться, что `corpship` зелёная (тесты, `bun run lint`, `bun run typecheck`) и рабочее дерево чистое.
2. Собрать инсталлятор по «Сборке», прогнать «Проверку сборки», записать `sha256sum` файла.
3. Поставить тег на коммит, с которого собран инсталлятор, и запушить его:
   `git tag corp-vX.Y.Z <коммит> && git push corp refs/tags/corp-vX.Y.Z`. Переставить уже запушенный тег:
   `git tag -f corp-vX.Y.Z <коммит> && git push -f corp refs/tags/corp-vX.Y.Z`.
4. Создать релиз с описанием и файлом:
   `gh release create corp-vX.Y.Z packages/desktop/dist/opencode-desktop-win-x64.exe --repo TeqquilaSunset/opencode-desktop-corp --verify-tag --title "..." --notes-file <файл>`.
5. Сверить у ассета размер и `digest` с локальным `sha256`.

- Тег указывает на тот же коммит, с которого собран инсталлятор. Коммиты после релиза (например, только
  с документацией) тег не двигают.
- `gh release create` публикует релиз после загрузки файла; пока файл идёт, релиз остаётся черновиком.
  Счётчики процесса `gh` сетевые отправки не показывают — скорость смотрите на сетевом адаптере. Если
  загрузка затянулась, повторите её через `curl`: `POST` с телом файла на
  `https://uploads.github.com/repos/TeqquilaSunset/opencode-desktop-corp/releases/<id>/assets?name=<имя>`
  с токеном из `gh auth token`, затем опубликуйте черновик командой `gh release edit <тег> --draft=false`.

## Что осталось (осознанно)

- Картинки в ответах агента загружаются со своих адресов: это содержимое сессии.
- Встроенный браузер — обычный Chromium и ходит туда, куда идёт пользователь.
- Ссылки «Помощь» и «Обратная связь» ведут на `https://opencode.ai/desktop-feedback`, открываются только
  по клику (см. «Возможные доработки»).

## Возможные доработки

В порядке приоритета; ничего из этого не сделано.

1. **Ссылки «Помощь» и «Обратная связь».** `https://opencode.ai/desktop-feedback` открывают по клику
   три места: кнопка «Помощь» в боковой панели (`app/src/shell/titlebar/titlebar.tsx`), пункт «Помощь» на
   Home (`app/src/home/projects/controller.tsx`) и ссылка внизу «Предпочтений»
   (`app/src/settings/general/general.tsx`). Заменить адресом внутренней документации или убрать.
2. **Изолированный профиль для проверок.** `OPENCODE_DESKTOP_USER_DATA` читается только при
   `debugBuild(build)` (`src/main/lifecycle/configure.ts`), а упакованная dev-сборка под это условие не
   попадает. Из-за этого каждую проверку упакованного клиента приходится делать в рабочем профиле.
   Разрешить переопределение профиля в corp-сборке.
3. **Своя идентичность сборки.** Сейчас corp-клиент неотличим от стокового dev-канала: appId
   `ai.opencode.desktop.dev`, имя «OpenCode Dev», общий профиль. Задать собственные appId, имя и значок
   (`src/main/identity.ts`, `electron-builder.config.ts`), чтобы клиент ставился рядом с любым стоковым
   каналом.
4. **Протокол `opencode://`.** Сборка регистрирует его как стоковая (`src/main/lifecycle/environment.ts`),
   и на машине со стоковым OpenCode Desktop обработчик достанется тому, кто установлен последним.
   В corp-сборке локального CLI нет — регистрацию можно снять.
5. **Размер `app.asar` (~250 МБ).** Source maps (`sourcemap: true` в `electron-vite.config.ts`, ~35 МБ),
   `lighthouse` и `puppeteer-core` для аудита страниц встроенного браузера (десятки МБ), нативная
   библиотека node-pty в `app.asar.unpacked` — после удаления плагинов `ssh` и `wsl` её импортирует только
   `gui-plugins/src/wsl/runtime.ts`.
6. **Мёртвый код.** Никем не импортируются: `background-service-machine`, `cli-stages`, `cli-version`,
   `desktop-cli-state`, `sidecar-probe` (`src/main/service/`). Подключены, но ни на что не влияют:
   `background-notice*` (`src/main/lifecycle/`), `shell-env`. Лежат без дела исходники плагинов `ssh`,
   `wsl`, `pairing`, `updater` (`gui-plugins/src/`), скачивание CLI в `script/utils.ts`, строки i18n
   (`keepServiceRunning`, `error.page.report.*`, `error.page.action.checkUpdates`).
7. **Текст страницы ошибки в остальных локалях.** `error.page.description.localServerStartup` переписан
   только для `en` и `ru`; в других языках осталось «ошибка при запуске локального сервера».
8. **Адрес с путём.** `background-service.ts` берёт `url.origin`, а `sidecar-credentials.ts` сравнивает
   origin. Для публикации за reverse proxy с префиксом (`https://host/opencode`) нужно хранить и сравнивать
   базовый путь.
9. **Пароль в переменной окружения** виден всем процессам пользователя. Вариант усиления — Windows
   Credential Manager или DPAPI с доставкой через GPO-скрипт.
10. **CI форка.** Все workflow upstream срабатывают на ветки `dev`, `beta`, `production` и свои теги, push
    в `corpship` ничего не запускает. Добавить сборку `opencode-desktop-win-x64.exe` по тегу `corp-v*`
    или вручную.
11. **Автоматическая проверка бандлов.** Скрипт после сборки, который падает, если в `out/` появился
    `opencode.ai/update`, `api.github.com`, `s2/favicons`, `captureException`, а в `dist/` — `opencode-cli*`
    (сейчас это делается руками по списку из «Проверки сборки»).

## Что проверено и что нет

Проверено 2026-12-11 на Windows 10 x64 против изолированных серверов `opencode-cli` 2.5.0 (запуск
клиента из чистого окружения, с записью всех запросов):

- подключение к серверу с паролем на `127.0.0.1`, `127.0.0.2` и `192.168.56.1`; запросы идут только к
  серверу, внешних нет;
- запросы на запись через клиент: создание и удаление сессии, загрузка файла (путь вложений в corp-сборке);
- «Добавить сервер» через UI, выбор папки через ФС сервера, экраны отказа (нет адреса, неверный пароль,
  сервер недоступен);
- юнит-тесты затронутых пакетов, `bun run lint` и `bun run typecheck` в корне;
- содержимое `app.asar` совпадает с бандлами из `out/`.

Не проверялось:

- диалог с моделью (отправка промпта и ответ): у тестовых серверов не было провайдеров;
- `https://` с корпоративным сертификатом;
- установка NSIS-пакета на чистой машине.

## Обновление на новую версию upstream

1. Склонировать тег `vX.Y.Z` (shallow).
2. Наложить изменения форка: `git log --oneline v2.5.0..corpship` — список коммитов, таблица выше —
   что именно меняется и где.
3. Пересобрать, прогнать тесты и проверки из этого файла, выпустить тег `corp-vX.Y.Z`.
