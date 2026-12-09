import { Context, Effect, Layer } from "effect"
import { SidecarChanged } from "../../shared/ipc-rpc/events"
import { emitIpcEvent } from "../ipc-events"
import { getRendererWindows } from "../windows"
import { SidecarCredentials } from "./sidecar-credentials"

export * as BackgroundService from "./background-service"

// Corporate build: this app ships no CLI and never spawns a local server. Both `connection` and
// `reconnect` return a fixed endpoint from the environment, so the renderer treats the corporate
// backend exactly like the sidecar it replaced (same origin, same injected Basic credential).
export interface Interface {
  readonly connection: Effect.Effect<SidecarCredentials.Data>
  readonly reconnect: Effect.Effect<SidecarCredentials.Data>
}

export class Service extends Context.Service<Service, Interface>()("opencode/desktop/BackgroundService") {}

const corpEndpoint = Effect.fn("BackgroundService.corpEndpoint")(function* () {
  const raw = process.env.OPENCODE_CORP_SERVER_URL

  if (!raw || !URL.canParse(raw)) {
    const message = "OPENCODE_CORP_SERVER_URL is not set or is not a valid URL"
    yield* Effect.logError(message)

    return yield* Effect.die(new Error(message))
  }

  const url = new URL(raw)

  if (url.protocol !== "http:" && url.protocol !== "https:")
    yield* Effect.die(new Error(`OPENCODE_CORP_SERVER_URL must be http(s), got ${url.protocol}`))

  const data: SidecarCredentials.Data = {
    url: url.origin,
    password: process.env.OPENCODE_CORP_SERVER_PASSWORD || null,
  }

  SidecarCredentials.set(data)
  // Every window moves its requests and event stream to this origin, like the original reconnect path.
  getRendererWindows().forEach((win) => emitIpcEvent(win.webContents, new SidecarChanged({ url: data.url })))

  return data
})

export const layer = Layer.succeed(Service, {
  connection: corpEndpoint(),
  reconnect: corpEndpoint(),
})
