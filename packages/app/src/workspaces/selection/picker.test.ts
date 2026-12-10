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
  test("always uses the server picker: the corporate build has no local server filesystem", () => {
    expect(directoryPickerKind("desktop", local, local.http.url)).toBe("server")
    expect(
      directoryPickerKind("desktop", { type: "http", http: { url: "http://localhost:28894" } }, local.http.url),
    ).toBe("server")
    expect(directoryPickerKind("desktop", remote, local.http.url)).toBe("server")
    expect(directoryPickerKind("web", local, local.http.url)).toBe("server")
  })
})
