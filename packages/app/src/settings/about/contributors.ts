const CREDITED_CONTRIBUTORS = 16

let request: Promise<number> | undefined

export const FALLBACK_OTHER_CONTRIBUTORS = 935

export function otherContributorCount(link: string | null) {
  const total = Number.parseInt(link?.match(/[?&]page=(\d+)[^>]*>;\s*rel="last"/)?.[1] ?? "", 10)

  if (!Number.isFinite(total) || total <= CREDITED_CONTRIBUTORS) return FALLBACK_OTHER_CONTRIBUTORS

  return total - CREDITED_CONTRIBUTORS
}

// Corporate build: the colophon asks no API for the count; it shows the number the last release shipped with.
export function loadOtherContributorCount(_fetcher: typeof fetch) {
  request ??= Promise.resolve(FALLBACK_OTHER_CONTRIBUTORS)

  return request
}
