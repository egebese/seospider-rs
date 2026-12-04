import * as React from "react"

export type View = "overview" | "urls" | "issues" | "exports" | "crawls"

export type Route = {
  view: View
  /** The tab and filter the URL explorer shows. */
  tab: string
  filter: string
  /** The URL open in the detail panel. */
  url: string | null
}

const VIEWS: View[] = ["overview", "urls", "issues", "exports", "crawls"]

function parse(hash: string): Route {
  const [path, search = ""] = hash.replace(/^#\/?/, "").split("?")
  const params = new URLSearchParams(search)
  return {
    view: VIEWS.find((view) => view === path) ?? "overview",
    tab: params.get("tab") ?? "internal",
    filter: params.get("filter") ?? "all",
    url: params.get("url"),
  }
}

function format(route: Route): string {
  if (route.view !== "urls") return `#/${route.view}`
  const params = new URLSearchParams({ tab: route.tab, filter: route.filter })
  if (route.url) params.set("url", route.url)
  return `#/urls?${params}`
}

function subscribe(onChange: () => void) {
  window.addEventListener("hashchange", onChange)
  return () => window.removeEventListener("hashchange", onChange)
}

/**
 * The view lives in the location hash, so a reload, the back button and a pasted link all land
 * on the same tab, filter and open URL.
 */
export function useRoute(): [Route, (next: Partial<Route>) => void] {
  const hash = React.useSyncExternalStore(subscribe, () => window.location.hash)
  const route = React.useMemo(() => parse(hash), [hash])
  const navigate = React.useCallback((next: Partial<Route>) => {
    const current = parse(window.location.hash)
    // Moving to another tab or filter closes the detail panel: its URL belongs to the old rows.
    const leavesRows =
      (next.tab !== undefined && next.tab !== current.tab) ||
      (next.filter !== undefined && next.filter !== current.filter)
    window.location.hash = format({
      ...current,
      ...(leavesRows ? { url: null } : {}),
      ...next,
    })
  }, [])
  return [route, navigate]
}
