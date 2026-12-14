import { expect, test } from "bun:test"
import { EventEmitter } from "node:events"
import type { BrowserWindow, Session, WebContents } from "electron"
import { SidecarCredentials, type Data } from "../service/sidecar-credentials"
import { allowRendererPermissions, receivesPluginPort, wireImagePolicy } from "./security"

type RequestHandler = NonNullable<Parameters<Session["setPermissionRequestHandler"]>[0]>

type CheckHandler = NonNullable<Parameters<Session["setPermissionCheckHandler"]>[0]>

type Permission = Parameters<RequestHandler>[1]

type RequestDetails = Parameters<RequestHandler>[3]

type CheckDetails = Parameters<CheckHandler>[3]

type ImageListener = NonNullable<Parameters<Session["webRequest"]["onBeforeRequest"]>[1]>

const url = "oc://renderer/index.html"

const origin = "oc://renderer"

function createSession() {
  let request: RequestHandler | null = null
  let checkHandler: CheckHandler | null = null

  // SAFETY: allowRendererPermissions touches only setPermissionRequestHandler and setPermissionCheckHandler.
  // oxlint-disable-next-line anti-slop/no-chained-type-assertions -- see SAFETY above
  const session = {
    setPermissionRequestHandler(handler: RequestHandler | null) {
      request = handler
    },
    setPermissionCheckHandler(handler: CheckHandler | null) {
      checkHandler = handler
    },
  } as unknown as Session

  const sender = (id: number) => {
    // SAFETY: permission handlers read only `webContents.id`.
    return { id } as WebContents
  }

  const ask = (
    id: number,
    permission: Permission,
    details: RequestDetails = { requestingUrl: url, isMainFrame: true },
  ) =>
    new Promise<boolean>((resolve) => {
      if (!request) throw new Error("Missing permission request handler")
      request(sender(id), permission, resolve, details)
    })

  const check = (
    id: number | null,
    permission: Permission,
    details: CheckDetails = { requestingUrl: url, isMainFrame: true },
  ) => {
    if (!checkHandler) throw new Error("Missing permission check handler")

    return checkHandler(id === null ? null : sender(id), permission, origin, details)
  }

  return { session, ask, check }
}

function createWindow(id: number, session: Session) {
  let destroyed = false
  const winEvents = new EventEmitter()
  const contentsEvents = new EventEmitter()

  // SAFETY: allowRendererPermissions reads only `isDestroyed`, `once`, and `webContents` (`id`, `session`, `isDestroyed`, `once`).
  // oxlint-disable-next-line anti-slop/no-chained-type-assertions -- see SAFETY above
  const win = {
    isDestroyed: () => destroyed,
    once: winEvents.once.bind(winEvents),
    webContents: {
      id,
      session,
      isDestroyed: () => destroyed,
      once: contentsEvents.once.bind(contentsEvents),
    },
  } as unknown as BrowserWindow

  return {
    win,
    close() {
      destroyed = true
      contentsEvents.emit("destroyed")
      winEvents.emit("closed")
    },
  }
}

function createRequestSession() {
  let listener: ImageListener | null = null
  let registrations = 0

  // SAFETY: wireImagePolicy touches only webRequest.onBeforeRequest.
  // oxlint-disable-next-line anti-slop/no-chained-type-assertions -- see SAFETY above
  const session = {
    webRequest: {
      onBeforeRequest(filter: Parameters<Session["webRequest"]["onBeforeRequest"]>[0], handler: ImageListener) {
        expect(filter).toEqual({ urls: ["http://*/*", "https://*/*"] })
        registrations += 1
        listener = handler
      },
    },
  } as unknown as Session

  // Whether the listener cancels a GET of `resourceType` to `url`.
  const blocked = (url: string, resourceType: Parameters<ImageListener>[0]["resourceType"]) =>
    new Promise<boolean>((resolve) => {
      if (!listener) throw new Error("Missing request listener")
      listener({ id: 1, url, method: "GET", resourceType, referrer: "", timestamp: 0, uploadData: [] }, (response) =>
        resolve(response.cancel === true),
      )
    })

  return { session, blocked, registrations: () => registrations }
}

test("loads an image over http(s) from the configured server only", async () => {
  const previous = SidecarCredentials.get()
  const shared = createRequestSession()

  // SAFETY: wireImagePolicy reads only `webContents.session`.
  // oxlint-disable-next-line anti-slop/no-chained-type-assertions -- see SAFETY above
  const window = { webContents: { session: shared.session } } as unknown as BrowserWindow

  wireImagePolicy(window)

  // Until the configured server is known, no address over http(s) is one to load an image from.
  expect(await shared.blocked("https://picsum.photos/24/24?session=ses_1", "image")).toBe(true)
  expect(await shared.blocked("http://127.0.0.1:4096/shot.png", "image")).toBe(true)

  SidecarCredentials.set({ url: "http://127.0.0.1:4096", password: "secret" })

  expect(await shared.blocked("http://127.0.0.1:4096/api/file?path=shot.png", "image")).toBe(false)
  expect(await shared.blocked("https://picsum.photos/24/24?session=ses_1", "image")).toBe(true)
  expect(await shared.blocked("http://127.0.0.1:4097/logo.png", "image")).toBe(true)
  expect(await shared.blocked("http://localhost:4096/logo.png", "image")).toBe(true)
  expect(await shared.blocked("https://127.0.0.1:4096/logo.png", "image")).toBe(true)

  // The rule is about images: the server's API, and anything else a page asks for, is not its business.
  expect(await shared.blocked("https://picsum.photos/24/24", "xhr")).toBe(false)
  expect(await shared.blocked("https://picsum.photos/report", "ping")).toBe(false)

  // The server's own images do not depend on its credential.
  SidecarCredentials.set({ url: "http://127.0.0.1:4096", password: null })
  expect(await shared.blocked("http://127.0.0.1:4096/shot.png", "image")).toBe(false)

  // Every window of a session shares one listener.
  wireImagePolicy(window)
  expect(shared.registrations()).toBe(1)

  // SAFETY: `get` returned this value before the test, so `set` takes it back.
  SidecarCredentials.set(previous as Data)
})

test("retains permissions across all live windows on a shared session and revokes closed ones", async () => {
  const shared = createSession()
  const first = createWindow(1, shared.session)
  const second = createWindow(2, shared.session)

  allowRendererPermissions(first.win)
  allowRendererPermissions(second.win)

  const audioReq: RequestDetails = { requestingUrl: url, isMainFrame: true, mediaTypes: ["audio"] }
  const audioCheck: CheckDetails = { requestingUrl: url, isMainFrame: true, mediaType: "audio" }

  expect(await shared.ask(1, "notifications")).toBe(true)
  expect(await shared.ask(2, "notifications")).toBe(true)
  expect(await shared.ask(99, "notifications")).toBe(false)

  expect(shared.check(1, "clipboard-sanitized-write")).toBe(true)
  expect(shared.check(2, "clipboard-sanitized-write")).toBe(true)
  expect(shared.check(99, "clipboard-sanitized-write")).toBe(false)

  expect(await shared.ask(1, "media", audioReq)).toBe(true)
  expect(shared.check(1, "media", audioCheck)).toBe(true)

  second.close()
  expect(await shared.ask(2, "notifications")).toBe(false)
  expect(shared.check(2, "clipboard-sanitized-write")).toBe(false)
  expect(await shared.ask(1, "notifications")).toBe(true)
  expect(shared.check(1, "clipboard-sanitized-write")).toBe(true)
  expect(await shared.ask(1, "media", audioReq)).toBe(true)

  first.close()
  expect(await shared.ask(1, "notifications")).toBe(false)
  expect(shared.check(null, "notifications", { isMainFrame: false })).toBe(false)
})

test("hands the plugin port only to the app's own document, never to a page the window went to", () => {
  const window = (url: string, destroyed = false) => ({
    isDestroyed: () => destroyed,
    webContents: { isDestroyed: () => false, mainFrame: { url } },
  })

  expect(receivesPluginPort(window(url))).toBe(true)
  expect(receivesPluginPort(window("oc://renderer/settings.html#/browser"))).toBe(true)
  // A web page, a preview, another host on the app's scheme and an address that only looks like the app's.
  expect(receivesPluginPort(window("https://evil.test/"))).toBe(false)
  expect(receivesPluginPort(window("oc-preview://file/index.html"))).toBe(false)
  expect(receivesPluginPort(window("oc://evil/index.html"))).toBe(false)
  expect(receivesPluginPort(window("https://renderer.evil.test/oc://renderer/index.html"))).toBe(false)
  expect(receivesPluginPort(window(""))).toBe(false)
  expect(receivesPluginPort(window(url, true))).toBe(false)
})