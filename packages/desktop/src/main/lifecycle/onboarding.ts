import { Effect, FileSystem, Option, Path, Predicate } from "effect"
import { scoped } from "../native/logging"
import { hasExistingAppState } from "../storage/install-state"
import { FIRST_LAUNCH_ONBOARDING_COMPLETE_KEY } from "../storage/keys"
import { getStore } from "../storage/store"
import {
  createMainOnboardingState,
  selectOnboardingPending,
  transitionMainOnboarding,
  type MainOnboardingEvent,
} from "./onboarding-machine"

const onboarding = { state: createMainOnboardingState() }

// Records completion at once; the caller runs the directory it is handed.
const dispatch = (event: MainOnboardingEvent) => {
  const next = transitionMainOnboarding(onboarding.state, event)
  onboarding.state = next.state

  if (next.commands.some((command) => command.type === "persist-complete"))
    getStore().set(FIRST_LAUNCH_ONBOARDING_COMPLETE_KEY, true)

  return next.commands
}

export const initializeFirstLaunchOnboarding = Effect.fn("Onboarding.initialize")(function* (userDataPath: string) {
  const store = getStore()
  const current = store.get(FIRST_LAUNCH_ONBOARDING_COMPLETE_KEY)

  if (Predicate.isBoolean(current)) {
    dispatch({ type: "initialized", complete: current })

    return current
  }

  const fs = yield* FileSystem.FileSystem
  const path = yield* Path.Path
  const names = (yield* fs.exists(userDataPath)) ? yield* fs.readDirectory(userDataPath) : []

  const entries = yield* Effect.forEach(
    names,
    Effect.fnUntraced(function* (name) {
      const info = yield* fs.stat(path.join(userDataPath, name)).pipe(Effect.option)

      return { name, directory: Option.isSome(info) && info.value.type === "Directory" }
    }),
    { concurrency: "unbounded" },
  )

  const complete = hasExistingAppState(entries)
  store.set(FIRST_LAUNCH_ONBOARDING_COMPLETE_KEY, complete)
  dispatch({ type: "initialized", complete })

  return complete
})

export const isFirstLaunchOnboardingPending = Effect.fn("Onboarding.isPending")(function* () {
  const pending = selectOnboardingPending(onboarding.state)
  yield* scoped("onboarding", Effect.logInfo("first launch onboarding pending checked", { pending }))

  return pending
})

export const finishFirstLaunchOnboarding = Effect.fn("Onboarding.finish")(function* (createDefaultProject: boolean) {
  // Corporate build: the server is remote, so a directory made in this account's Documents is no project of
  // its. The first launch only records that onboarding is done, whichever project the window asked for.
  const commands = dispatch({ type: "finish.requested", directory: null })

  if (commands.length === 0) {
    yield* scoped("onboarding", Effect.logInfo("first launch onboarding already completed"))

    return null
  }

  yield* scoped("onboarding", Effect.logInfo("first launch onboarding completed", { createDefaultProject }))

  return null
})
