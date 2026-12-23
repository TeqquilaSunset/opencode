# OpenCode Corp (Rune) — корпоративный клиент OpenCode Desktop

Ветка форка `corpship-rune`: корпоративная сборка настольного клиента OpenCode Desktop на базе
upstream `anomalyco/opencode` тега **v2.6.7** (Rust / Rune). В репозитории оставлен только клиент:
`packages/desktop`.

Клиент подключается только к настроенному серверу OpenCode (`OPENCODE_CORP_SERVER_URL` +
`OPENCODE_CORP_SERVER_PASSWORD`), не запускает локальный сервер/CLI, не обновляется сам и не делает
сетевых запросов никуда, кроме сервера.

Что вырезано, как устроен сетевой запрет, как собрать и что проверено — в [CORP.md](CORP.md).

Лицензия — [LICENSE](LICENSE).
