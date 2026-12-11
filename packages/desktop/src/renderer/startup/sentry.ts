import pkg from "../../../package.json"

export function desktopVersion() {
  return import.meta.env.OPENCODE_VERSION ?? pkg.version
}

// Corporate build: no crash reporting. Sentry is never initialized, whatever the build environment holds, so no
// crash or session of this app leaves the machine, and the error page offers no Report.
export async function initializeSentry(_version: string) {}
