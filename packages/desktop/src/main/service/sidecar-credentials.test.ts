import { describe, expect, test } from "bun:test"
import { authorization, isOrigin, ready } from "./sidecar-credentials"

const sidecar = { url: "http://127.0.0.1:4096", password: "secret" }

const expected = `Basic ${Buffer.from("opencode:secret").toString("base64")}`

describe("sidecar authorization", () => {
  test("adds the Basic credential only for the sidecar origin", () => {
    expect(authorization(sidecar, "http://127.0.0.1:4096/api/session?limit=1")).toBe(expected)
    expect(authorization(sidecar, "http://127.0.0.1:4097/api/session")).toBeUndefined()
    expect(authorization(sidecar, "http://localhost:4096/api/session")).toBeUndefined()
    expect(authorization(sidecar, "https://127.0.0.1:4096/api/session")).toBeUndefined()
    expect(authorization(sidecar, "not a url")).toBeUndefined()
    expect(authorization(undefined, "http://127.0.0.1:4096/api/session")).toBeUndefined()
    expect(authorization({ url: sidecar.url, password: null }, "http://127.0.0.1:4096/api/session")).toBeUndefined()
  })

  test("tells the sidecar's own origin apart without a credential", () => {
    expect(isOrigin(sidecar, "http://127.0.0.1:4096/api/session?limit=1")).toBe(true)
    expect(isOrigin(sidecar, "http://127.0.0.1:4097/api/session")).toBe(false)
    expect(isOrigin(sidecar, "http://localhost:4096/api/session")).toBe(false)
    expect(isOrigin(sidecar, "https://127.0.0.1:4096/api/session")).toBe(false)
    expect(isOrigin(sidecar, "not a url")).toBe(false)
    expect(isOrigin(undefined, "http://127.0.0.1:4096/api/session")).toBe(false)
    expect(isOrigin({ url: sidecar.url, password: null }, "http://127.0.0.1:4096/api/session")).toBe(true)
  })

  test("hands the renderer the origin only", () => {
    expect(ready(sidecar)).toEqual({ url: sidecar.url })
  })
})
