// Corporate build: no bundled CLI and no local service to discover. The probe stays a no-op; the
// endpoint comes from OPENCODE_CORP_SERVER_URL via the background service.
export function startSidecarProbe() {}

/** The probe's result, once: always none in the corporate build. */
export function takeSidecarProbe(): Promise<undefined> {
  return Promise.resolve(undefined)
}
