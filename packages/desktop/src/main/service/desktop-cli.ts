export * as DesktopCli from "./desktop-cli"

import { Context, Effect, Layer } from "effect"

export interface Resolved {
  readonly version: string
  readonly command: readonly string[]
  readonly binary?: string
}

export interface Interface {
  readonly resolve: Effect.Effect<Resolved>
  readonly install: Effect.Effect<string, Error>
}

export class Service extends Context.Service<Service, Interface>()("opencode/desktop/DesktopCli") {}

// Corporate build: the app ships no CLI and never resolves, stages or runs one; it only connects to a server that
// is already running. Plugins that ask for the CLI get this stub, and installing one is refused.
export const layer = Layer.succeed(
  Service,
  {
    resolve: Effect.succeed({ version: "corp", command: ["opencode"], binary: undefined } satisfies Resolved),
    install: Effect.fail(new Error("This build ships no CLI: it connects to an existing OpenCode server")),
  },
)
