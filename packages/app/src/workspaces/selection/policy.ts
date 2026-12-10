import type { Platform } from "@/runtime/platform/platform"

export function directoryPickerKind(_platform: Platform["platform"], _server: unknown, _ownUrl?: string) {
  // Corporate build: the backend is always remote — the machine running this app has no server
  // filesystem, so directory selection always goes through the server-side picker.
  return "server" as const
}
