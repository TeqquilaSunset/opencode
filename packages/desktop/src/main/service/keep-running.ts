import { BACKGROUND_NOTICE_SHOWN_KEY } from "../storage/keys"
import { getStore } from "../storage/store"

/** Corporate build: the app runs no background service, so nothing outlives the app when it quits. */
export function getKeepServiceRunning() {
  return false
}

export function setKeepServiceRunning(_enabled: boolean) {}

export function getBackgroundNoticeShown() {
  return getStore().get(BACKGROUND_NOTICE_SHOWN_KEY) === true
}

export function setBackgroundNoticeShown() {
  getStore().set(BACKGROUND_NOTICE_SHOWN_KEY, true)
}
