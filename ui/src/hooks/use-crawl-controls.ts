import * as React from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"

import { api, type ConfigPatch } from "@/lib/api"

export type CrawlMode = "spider" | "list"

export type CrawlControls = {
  mode: CrawlMode
  setMode: (mode: CrawlMode) => void
  /** The start URL of a spider crawl, as typed. */
  url: string
  setUrl: (url: string) => void
  /** The pasted text of a list crawl, one URL per line. */
  list: string
  setList: (list: string) => void
  /** The URLs in `list`, each with a scheme. */
  listUrls: string[]
  canStart: boolean
  starting: boolean
  start: () => void
  stop: () => void
}

/** `example.com` is what people type; the crawler needs a scheme. */
function withScheme(input: string): string {
  const trimmed = input.trim()
  return /^https?:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`
}

export function useCrawlControls(patch: ConfigPatch, initialUrl: string): CrawlControls {
  const client = useQueryClient()
  const [mode, setMode] = React.useState<CrawlMode>("spider")
  const [url, setUrl] = React.useState(initialUrl)
  const [list, setList] = React.useState("")

  const listUrls = React.useMemo(
    () =>
      list
        .split(/\s+/)
        .filter((line) => line.length > 0)
        .map(withScheme),
    [list]
  )

  const refresh = () => client.invalidateQueries({ queryKey: ["progress"] })

  const crawl = useMutation({
    mutationFn: () =>
      api.crawl(
        mode === "list"
          ? { urls: listUrls, config: patch }
          : { url: withScheme(url), config: patch }
      ),
    onSuccess: refresh,
    onError: (error) => toast.error("The crawl did not start", { description: error.message }),
  })

  const stop = useMutation({
    mutationFn: api.stop,
    onSuccess: refresh,
    onError: (error) => toast.error("Could not stop the crawl", { description: error.message }),
  })

  const canStart = mode === "list" ? listUrls.length > 0 : url.trim().length > 0

  return {
    mode,
    setMode,
    url,
    setUrl,
    list,
    setList,
    listUrls,
    canStart,
    starting: crawl.isPending,
    start: () => canStart && crawl.mutate(),
    stop: () => stop.mutate(),
  }
}
