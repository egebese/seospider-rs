// The window's only source of data: the `sf` server's JSON API. Nothing is computed here that
// the engine already computes; these are the shapes `crates/sfcli/src/gui.rs` returns.

export type Progress = {
  running: boolean
  stopping: boolean
  phase: string
  done: number
  queued: number
  in_flight: number
  current: string
  elapsed_ms: number
  status: string
  start_url: string
  has_crawl: boolean
  version: number
}

export type FilterView = {
  key: string
  label: string
  /** The registry key the filter resolves to; an issue links to its filter by this. */
  id: string | null
  count: number
}
export type TabView = { key: string; label: string; filters: FilterView[] }

export type CrawlState = {
  status: string
  start_url: string
  has_crawl: boolean
  running: boolean
  version: number
  urls: number
  issues: number
  loaded_from: string | null
  tabs: TabView[]
}

export type IssueRow = {
  key: string
  label: string
  tab: string
  tabTitle: string
  severity: string
  priority: string
  count: number
  pct: number
  description: string
  tip: string
  examples: string[]
}

export type Overview = {
  meta: {
    name: string
    mode: string
    startUrls: string[]
    startedAt: string
    finishedAt: string | null
    durationMs: number
    urlsEncountered: number
    urlsCrawled: number
    internalUrls: number
    externalUrls: number
    indexableUrls: number
    nonIndexableUrls: number
    blockedInternal: number
    totalSizeBytes: number
    version: string
  }
  issues: IssueRow[]
  statusBuckets: Record<string, number>
  kinds: Record<string, number>
  depths: Record<string, number>
  indexability: Record<string, number>
  errors: string[]
  urls: number
  urlsWithIssues: number
  avgResponseMs: number | null
  links: number
  sitemaps: number
}

export type Grid = {
  tab: string
  filter: string
  columns: string[]
  rows: string[][]
  /** Rows matching the search, before paging. */
  count: number
  /** Rows in the filter, before the search. */
  total: number
  offset: number
  error?: string
}

export type GridQuery = {
  tab: string
  filter: string
  search: string
  sort: number | null
  desc: boolean
  offset: number
  limit: number
}

export type LinkRow = {
  from: string
  to: string
  type: string
  anchor: string | null
  alt: string | null
  rel: string | null
  target: string | null
  follow: boolean
  position: string
}

export type IssueDetail = {
  key: string
  label: string
  tab: string
  tab_title: string
  severity: string
  priority: string
  description: string
  tip: string
}

export type PageDetail = {
  address: string
  final_url: string | null
  status_code: number
  status: string
  indexability: string
  indexability_status: string | null
  content_type: string | null
  content_kind: string
  content_length: number | null
  word_count: number | null
  response_time_ms: number | null
  crawl_depth: number
  folder_depth: number
  titles: string[]
  meta_descriptions: string[]
  h1: string[]
  h2: string[]
  canonical: string[]
  meta_robots: string[]
  redirect_url: string | null
  redirect_chain: string[]
  unique_inlinks: number
  unique_outlinks: number
  external_outlinks: number
  link_score: number
  issues: string[]
  issue_details: IssueDetail[]
  images: { src: string; alt: string | null; width: number | null; height: number | null }[]
  structured_data_types: string[]
  inlinks: { total: number; rows: LinkRow[] }
  outlinks: { total: number; rows: LinkRow[] }
  fields: [string, string][]
  screenshot: string | null
  console_errors: string[]
}

export type SavedCrawl = {
  databaseId: number
  name: string
  project: string
  mode: string
  startUrl: string
  startedAt: string
  finishedAt: string
  urls: number
  issues: number
  pages: number
}

export type ReportInfo = {
  key: string
  label: string
  coverage: "table" | "bulk" | "overview" | "unavailable"
  note: string
}

export type ExportCatalog = {
  formats: string[]
  reports: ReportInfo[]
  bulk: string[]
}

export type SpecSummary = {
  version: string
  tabs: number
  filters: number
  issues: number
  reports: number
  columns: number
  mcpTools: number
}

export type ConfigValue = string | number | boolean
export type ConfigPatch = Record<string, ConfigValue>

export type CrawlRequest = {
  url?: string
  urls?: string[]
  config?: ConfigPatch
}

/** The server answers a refusal with `{ error }`; surface that text, not the status line. */
async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, init)
  const body = await response.json().catch(() => null)
  if (!response.ok) {
    throw new Error(body?.error ?? `${response.status} ${response.statusText}`)
  }
  return body as T
}

function post<T>(path: string, body?: unknown): Promise<T> {
  return request<T>(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
}

function query(params: Record<string, string | number | boolean | null>): string {
  const search = new URLSearchParams()
  for (const [key, value] of Object.entries(params)) {
    if (value !== null && value !== "") search.set(key, String(value))
  }
  return search.toString()
}

export const api = {
  progress: () => request<Progress>("/api/progress"),
  state: () => request<CrawlState>("/api/state"),
  overview: () => request<Overview>("/api/overview"),
  spec: () => request<SpecSummary>("/api/spec/summary"),
  config: () =>
    request<{ defaults: Record<string, unknown>; current: Record<string, unknown> }>(
      "/api/config"
    ),
  grid: (q: GridQuery) =>
    request<Grid>(
      `/api/tab?${query({
        tab: q.tab,
        filter: q.filter,
        search: q.search,
        sort: q.sort,
        desc: q.sort === null ? null : q.desc,
        offset: q.offset,
        limit: q.limit,
      })}`
    ),
  page: (url: string) => request<PageDetail>(`/api/page?${query({ url })}`),
  crawl: (body: CrawlRequest) => post<{ started: boolean }>("/api/crawl", body),
  stop: () => post<{ stopping: boolean }>("/api/stop"),
  open: (path: string) => post<{ loaded: boolean }>("/api/open", { path }),
  crawls: () => request<{ store: string; crawls: SavedCrawl[] }>("/api/crawls"),
  saveCrawl: () => post<{ databaseId: number }>("/api/crawls/save"),
  loadCrawl: (id: number) => post<{ loaded: boolean }>("/api/crawls/load", { id }),
  deleteCrawl: (id: number) =>
    request<{ deleted: boolean }>(`/api/crawls/${id}`, { method: "DELETE" }),
  exports: () => request<ExportCatalog>("/api/exports"),
  brief: () => request<{ markdown: string }>("/api/brief"),
}

export const exportUrl = {
  tab: (tab: string, filter: string, format: string) =>
    `/api/export/tab?${query({ tab, filter, format })}`,
  bulk: (name: string, format: string) => `/api/export/bulk?${query({ name, format })}`,
  report: (name: string, format: string) => `/api/export/report?${query({ name, format })}`,
}

/**
 * Fetch an export and hand it to the browser as a file.
 *
 * A plain link would also download the server's JSON refusal as if it were the export, so the
 * response is checked first and a refusal is thrown with its message.
 */
export async function download(url: string): Promise<string> {
  const response = await fetch(url)
  if (!response.ok) {
    const body = await response.json().catch(() => null)
    throw new Error(body?.error ?? `${response.status} ${response.statusText}`)
  }
  const name =
    /filename="([^"]+)"/.exec(response.headers.get("Content-Disposition") ?? "")?.[1] ??
    "export"
  const href = URL.createObjectURL(await response.blob())
  const link = document.createElement("a")
  link.href = href
  link.download = name
  link.click()
  URL.revokeObjectURL(href)
  return name
}
