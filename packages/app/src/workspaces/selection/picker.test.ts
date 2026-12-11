import { describe, expect, test } from "bun:test"
import { directoryPickerKind } from "./policy"

const local = {
  type: "sidecar",
  variant: "base",
  http: { url: "http://127.0.0.1:28894" },
} as const

const remote = {
  type: "plugin",
  key: "ssh:example",
  plugin: "ssh",
  status: { type: "ready", http: { url: "http://localhost:4096" } },
  authenticate: () => false,
  managed: true,
} as const

describe("directoryPickerKind", () => {
  test("always uses the server's picker in the corporate build", () => {
    // No connection is known to share this machine's filesystem: not the built-in server, nor that server added
    // again by hand under a loopback name, nor any other loopback server.
    expect(directoryPickerKind("desktop", local, local.http.url)).toBe("server")
    expect(
      directoryPickerKind("desktop", { type: "http", http: { url: "http://localhost:28894" } }, local.http.url),
    ).toBe("server")
    expect(
      directoryPickerKind("desktop", { type: "http", http: { url: "http://localhost:4096" } }, local.http.url),
    ).toBe("server")
    expect(
      directoryPickerKind("desktop", { type: "http", http: { url: "http://localhost:49374" } }, local.http.url),
    ).toBe("server")
    expect(directoryPickerKind("desktop", remote, local.http.url)).toBe("server")
    expect(
      directoryPickerKind("desktop", { ...remote, key: "wsl:Ubuntu", plugin: "wsl", managed: false }, local.http.url),
    ).toBe("server")
    expect(directoryPickerKind("web", local, local.http.url)).toBe("server")
  })
})
