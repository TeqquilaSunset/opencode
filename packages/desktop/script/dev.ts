import { $ } from "bun"
import { fileURLToPath } from "node:url"
import { prepareDevElectron } from "./dev-electron"

// Corporate build: the client connects to the server from OPENCODE_CORP_SERVER_URL, so a dev run
// prepares Electron and the icons only — no local CLI or server is built or downloaded.
async function main() {
  process.env.OPENCODE_CHANNEL = "local"
  process.env.OPENCODE_VERSION ??= `2.5.0-local-${Date.now()}`

  await Promise.all([
    $`bun run install-electron`,
    $`bun ./script/copy-icons.ts ${process.env.OPENCODE_CHANNEL ?? "dev"}`,
  ])

  if (process.platform === "darwin") process.env.ELECTRON_EXEC_PATH = await prepareDevElectron()

  await startDesktop(process.argv.slice(2))
}

async function startDesktop(args: string[]) {
  // Bun's implicit spawn environment omits values set during preparation.
  process.exitCode = await Bun.spawn(
    ["node", fileURLToPath(new URL("../bin/electron-vite.js", import.meta.resolve("electron-vite"))), "dev", ...args],
    { env: process.env, stdio: ["inherit", "inherit", "inherit"] },
  ).exited
}

await main()
