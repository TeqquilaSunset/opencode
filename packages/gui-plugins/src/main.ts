import { compose } from "@opencode/plugin/gui/host"
import context from "./context"
import btw from "./btw"
import debug from "./debug"
import terminal from "./terminal"
import file from "./file"
import review from "./review"
import details from "./details"
import microsoftOffice from "./microsoft-office"
import sources from "./sources"
import goal from "./goal"
import mcpApp from "./mcp-app"

/**
 * Built-in plugins with their main entries, by id; their ids stay reserved.
 *
 * Corporate build: `updater` (no update feed), and `pairing`, `ssh` and `wsl`, which run the CLI to start a
 * server on this machine or another one, are not built-ins here. Neither is `browser`: its pane is a Chromium
 * that requests whatever site a message or the person names. Keep this list and `renderer.ts` in step.
 */
export const builtins = compose({
  context,
  btw,
  debug: { ...debug, mainEntry: () => import("./debug/main") },
  terminal,
  file,
  review,
  details,
  "microsoft-office": microsoftOffice,
  sources,
  goal,
  "mcp-app": mcpApp,
})
