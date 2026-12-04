import * as React from "react"

import type { ConfigPatch, ConfigValue } from "@/lib/api"

// The settings the window offers. Each `key` is a configuration key of the engine, the same
// name a `.seospiderconfig` profile uses; the form edits a patch over the engine's defaults and
// never carries a default of its own.

export type Setting =
  | { key: string; kind: "switch"; label: string; description: string }
  | {
      key: string
      kind: "number"
      label: string
      description: string
      min: number
      max: number
      step?: number
      /** Shown only while this boolean setting is on. */
      when?: string
    }
  | { key: string; kind: "text"; label: string; description: string }
  | {
      key: string
      kind: "choice"
      label: string
      description: string
      options: { value: string; label: string }[]
    }

export type SettingGroup = { title: string; description: string; settings: Setting[] }

export const SETTING_GROUPS: SettingGroup[] = [
  {
    title: "Crawler",
    description: "How pages are fetched.",
    settings: [
      {
        key: "crawlerMode",
        kind: "choice",
        label: "Rendering",
        description:
          "JavaScript rendering loads every page in headless Chrome and audits the rendered DOM.",
        options: [
          { value: "STANDARD", label: "Text only" },
          { value: "RENDER", label: "JavaScript" },
        ],
      },
      {
        key: "maxThreads",
        kind: "number",
        label: "Threads",
        description: "Requests in flight at once.",
        min: 1,
        max: 64,
      },
      {
        key: "urlRequestsPerSecond",
        kind: "number",
        label: "Max URLs per second",
        description: "0 leaves the speed to the thread count.",
        min: 0,
        max: 1000,
        step: 0.5,
      },
      {
        key: "robotsTxtMode",
        kind: "choice",
        label: "robots.txt",
        description: "Whether disallowed URLs are crawled.",
        options: [
          { value: "RESPECT", label: "Respect" },
          { value: "IGNORE", label: "Ignore" },
          { value: "IGNORE_AND_REPORT", label: "Ignore, report" },
        ],
      },
      {
        key: "userAgent",
        kind: "text",
        label: "User agent",
        description: "Sent with every request and matched against robots.txt.",
      },
    ],
  },
  {
    title: "Limits",
    description: "Where the crawl stops.",
    settings: [
      {
        key: "limitCrawlTotal",
        kind: "switch",
        label: "Limit total URLs",
        description: "Stop once this many URLs have been requested.",
      },
      {
        key: "crawlTotalLimit",
        kind: "number",
        label: "Total URLs",
        description: "",
        min: 1,
        max: 50_000_000,
        when: "limitCrawlTotal",
      },
      {
        key: "limitSearchDepth",
        kind: "switch",
        label: "Limit crawl depth",
        description: "Ignore links found deeper than this many clicks from the start.",
      },
      {
        key: "searchDepthLimit",
        kind: "number",
        label: "Depth",
        description: "",
        min: 0,
        max: 1000,
        when: "limitSearchDepth",
      },
    ],
  },
  {
    title: "Resources",
    description: "What is requested besides HTML pages.",
    settings: [
      {
        key: "crawlImages",
        kind: "switch",
        label: "Images",
        description: "Request images to check their status and size.",
      },
      {
        key: "crawlCSS",
        kind: "switch",
        label: "CSS",
        description: "Request stylesheets.",
      },
      {
        key: "crawlJavaScript",
        kind: "switch",
        label: "JavaScript",
        description: "Request script files.",
      },
      {
        key: "crawlExternalLinks",
        kind: "switch",
        label: "External links",
        description: "Check the status of links that leave the site.",
      },
      {
        key: "crawlSitemaps",
        kind: "switch",
        label: "XML sitemaps",
        description: "Crawl the sitemaps robots.txt lists and compare them with the site.",
      },
    ],
  },
  {
    title: "Analysis",
    description: "Extra checks that cost time.",
    settings: [
      {
        key: "crawlAnalysis",
        kind: "switch",
        label: "Crawl analysis",
        description: "Link score, orphan pages and the other filters that need the whole crawl.",
      },
      {
        key: "nearDuplicateChecking",
        kind: "switch",
        label: "Near duplicates",
        description: "Compare page content with MinHash to find near-duplicate pages.",
      },
      {
        key: "extractJsonLd",
        kind: "switch",
        label: "Structured data",
        description: "Extract and validate JSON-LD.",
      },
      {
        key: "inspectAccessibility",
        kind: "switch",
        label: "Accessibility audit",
        description: "Run axe-core on every page in headless Chrome after the crawl.",
      },
    ],
  },
]

const STORAGE_KEY = "sf.crawl-settings"

function stored(): ConfigPatch {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}")
    return value !== null && typeof value === "object" ? (value as ConfigPatch) : {}
  } catch {
    return {}
  }
}

export type CrawlSettings = {
  /** What differs from the engine's defaults; sent with a crawl as its configuration. */
  patch: ConfigPatch
  set: (key: string, value: ConfigValue) => void
  reset: () => void
  /** The effective value of a setting: the user's change, or else the engine's default. */
  value: (key: string) => ConfigValue | undefined
}

/**
 * The user's changes to the crawl configuration, kept across reloads.
 *
 * Only what differs from the engine's default is stored, so the patch sent with a crawl is
 * exactly what the user chose and a new default in a later build is not masked by a stale copy.
 */
export function useCrawlSettings(
  defaults: Record<string, unknown> | undefined
): CrawlSettings {
  const [patch, setPatch] = React.useState<ConfigPatch>(stored)

  const set = React.useCallback(
    (key: string, value: ConfigValue) => {
      setPatch((previous) => {
        const next = { ...previous }
        if (defaults && defaults[key] === value) delete next[key]
        else next[key] = value
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next))
        return next
      })
    },
    [defaults]
  )

  const reset = React.useCallback(() => {
    localStorage.removeItem(STORAGE_KEY)
    setPatch({})
  }, [])

  const value = React.useCallback(
    (key: string): ConfigValue | undefined =>
      key in patch ? patch[key] : (defaults?.[key] as ConfigValue | undefined),
    [patch, defaults]
  )

  return { patch, set, reset, value }
}
