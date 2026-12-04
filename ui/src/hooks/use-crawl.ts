import * as React from "react"
import { keepPreviousData, useQuery } from "@tanstack/react-query"

import { api, type GridQuery, type Progress } from "@/lib/api"

/**
 * The poll everything else hangs off. It is quick while a crawl runs and slow otherwise, and its
 * `version` is part of every other query's key, so a new crawl refetches the window by itself.
 */
export function useProgress() {
  return useQuery({
    queryKey: ["progress"],
    queryFn: api.progress,
    refetchInterval: (query) => (query.state.data?.running ? 400 : 2500),
    refetchIntervalInBackground: true,
  })
}

export function useCrawlState(version: number | undefined) {
  return useQuery({
    queryKey: ["state", version],
    queryFn: api.state,
    enabled: version !== undefined,
    placeholderData: keepPreviousData,
  })
}

export function useOverview(version: number, enabled: boolean) {
  return useQuery({
    queryKey: ["overview", version],
    queryFn: api.overview,
    enabled,
  })
}

export function useGrid(version: number, q: GridQuery) {
  return useQuery({
    queryKey: ["grid", version, q],
    queryFn: () => api.grid(q),
    placeholderData: keepPreviousData,
  })
}

export function usePage(version: number, url: string | null) {
  return useQuery({
    queryKey: ["page", version, url],
    queryFn: () => api.page(url ?? ""),
    enabled: url !== null,
    retry: false,
  })
}

export type Throughput = {
  /** URLs per second over the last couple of seconds. */
  rate: number
  /** One point per poll since the crawl started, for the live chart. */
  history: { t: number; rate: number; done: number }[]
}

const WINDOW_MS = 2000
const HISTORY = 150

/**
 * Crawl speed, measured from the progress polls.
 *
 * The server reports how many URLs are done, not how fast; the rate is the slope of that count
 * over a short window, which is steadier than the difference between two consecutive polls.
 */
export function useThroughput(progress: Progress | undefined): Throughput {
  const samples = React.useRef<{ t: number; done: number }[]>([])
  const [throughput, setThroughput] = React.useState<Throughput>({ rate: 0, history: [] })
  const running = progress?.running ?? false
  const done = progress?.done ?? 0
  const elapsed = progress?.elapsed_ms ?? 0

  React.useEffect(() => {
    if (!running) {
      samples.current = []
      return
    }
    const list = samples.current
    // A count that went backwards is a new crawl: its samples do not belong with the old ones.
    if (list.length > 0 && done < list[list.length - 1].done) list.length = 0
    const starting = list.length === 0
    list.push({ t: elapsed, done })
    while (list.length > 2 && elapsed - list[0].t > WINDOW_MS) list.shift()
    const first = list[0]
    const span = elapsed - first.t
    const rate = span > 0 ? ((done - first.done) * 1000) / span : 0
    setThroughput((previous) => ({
      rate,
      history: [...(starting ? [] : previous.history), { t: elapsed, rate, done }].slice(
        -HISTORY
      ),
    }))
  }, [running, done, elapsed])

  return throughput
}
