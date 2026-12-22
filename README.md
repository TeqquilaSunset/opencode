# OpenCode Desktop — Corporate Build

> [!IMPORTANT]
> This repository holds the **corporate build of OpenCode Desktop**: a GUI-only client that bundles no CLI,
> starts no local server, checks for no updates and sends no telemetry. It fetches no model catalog of its
> own: the providers and models are whatever the server is configured with. It connects to the server
> named by `OPENCODE_CORP_SERVER_URL`. [CORP.md](CORP.md) has the connection settings, the build and the
> full list of differences from upstream.

Русская версия: [README.ru.md](README.ru.md)

## What is here

Only what the desktop client needs. The workspace packages:

| Package                 | What it is                                              |
| ----------------------- | ------------------------------------------------------- |
| `packages/desktop`      | The Electron shell: windows, security policy, packaging |
| `packages/app`          | The interface (SolidJS), the i18n dictionaries (en, ru) |
| `packages/gui-plugins`  | The built-in GUI plugins and their SDK guide            |
| `packages/session-ui`   | Session UI components                                   |
| `packages/ui`           | Shared UI components and themes                         |
| `packages/client`       | Typed client for the server API                         |
| `packages/protocol`     | Wire protocol schemas                                   |
| `packages/schema`       | Shared schemas                                          |
| `packages/plugin`       | The plugin SDK (`@opencode/plugin/gui`)                 |
| `packages/ai`           | Model metadata used by the plugin SDK                   |
| `packages/http-recorder`, `packages/httpapi-codegen`, `packages/patchmark`, `packages/util` | Support tooling |

Everything server-side (CLI, local server, TUI), the website, the SDKs and the upstream CI were removed:
the client talks to a remotely deployed OpenCode server only.

## Build (Windows)

```bash
bun install                                  # in the repository root
cd packages/desktop
OPENCODE_CHANNEL=dev bun run build           # bundles (electron-vite)
OPENCODE_CHANNEL=dev bunx electron-builder --win --x64 --publish never --config electron-builder.config.ts
# → dist/opencode-desktop-win-x64.exe (NSIS)
```

## Checks

```bash
bun run lint && bun run typecheck            # in the repository root
cd packages/app && bun run test:unit
cd packages/desktop && bun test --timeout 30000   # one installer test needs PowerShell 7
cd packages/gui-plugins && bun run test
```

The release checklist, the connection settings and the difference log live in [CORP.md](CORP.md).
