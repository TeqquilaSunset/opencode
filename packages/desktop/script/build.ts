#!/usr/bin/env bun
import { $ } from "bun"
import path from "node:path"
import { resolveChannel } from "./utils"
import { verifyBundles } from "./verify-bundles"

// Prepares resources/ (icons, metainfo) for OPENCODE_CHANNEL and builds the app into out/.
// Corporate build: no CLI is downloaded or copied — the app connects to a remote server only.
const dir = path.resolve(import.meta.dir, "..")

const channel = resolveChannel()

process.chdir(dir)

await $`bun ./script/copy-icons.ts ${channel}`

await $`bun ./script/copy-metainfo.ts ${channel}`

await $`bunx electron-vite build`

await verifyBundles(path.join(dir, "out"))
