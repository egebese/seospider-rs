const integer = new Intl.NumberFormat("en-US")
const compact = new Intl.NumberFormat("en-US", {
  notation: "compact",
  maximumFractionDigits: 1,
})

export function formatNumber(value: number): string {
  return integer.format(value)
}

export function formatCompact(value: number): string {
  return value < 10_000 ? integer.format(value) : compact.format(value)
}

export function formatPercent(part: number, whole: number): string {
  if (whole === 0) return "0%"
  const pct = (part / whole) * 100
  return `${pct >= 10 || pct === 0 ? Math.round(pct) : pct.toFixed(1)}%`
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms} ms`
  const seconds = ms / 1000
  if (seconds < 60) return `${seconds.toFixed(1)} s`
  const minutes = Math.floor(seconds / 60)
  const rest = Math.floor(seconds % 60)
  if (minutes < 60) return `${minutes}m ${String(rest).padStart(2, "0")}s`
  return `${Math.floor(minutes / 60)}h ${String(minutes % 60).padStart(2, "0")}m`
}

/** A running clock: `00:42`, `12:05`, `1:02:09`. */
export function formatClock(ms: number): string {
  const total = Math.floor(ms / 1000)
  const pad = (n: number) => String(n).padStart(2, "0")
  const hours = Math.floor(total / 3600)
  const clock = `${pad(Math.floor((total % 3600) / 60))}:${pad(total % 60)}`
  return hours > 0 ? `${hours}:${clock}` : clock
}

export function formatBytes(bytes: number): string {
  const units = ["B", "kB", "MB", "GB"]
  let value = bytes
  let unit = 0
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000
    unit += 1
  }
  return `${unit === 0 ? value : value.toFixed(1)} ${units[unit]}`
}

const relative = new Intl.RelativeTimeFormat("en", { numeric: "auto" })

export function formatRelative(iso: string): string {
  const then = Date.parse(iso)
  if (Number.isNaN(then)) return iso
  const seconds = Math.round((then - Date.now()) / 1000)
  const steps: [Intl.RelativeTimeFormatUnit, number][] = [
    ["day", 86_400],
    ["hour", 3600],
    ["minute", 60],
  ]
  for (const [unit, size] of steps) {
    if (Math.abs(seconds) >= size) return relative.format(Math.round(seconds / size), unit)
  }
  return relative.format(seconds, "second")
}

/** `all_inlinks` -> `All inlinks`, `issues/h1_missing` -> `Issues / H1 missing`. */
export function humanize(key: string): string {
  return key
    .split("/")
    .map((part) => {
      const words = part.replace(/_/g, " ").trim()
      return words.charAt(0).toUpperCase() + words.slice(1)
    })
    .join(" / ")
}

/** The path and query of a URL, for places where the host is already known. */
export function shortUrl(url: string): string {
  try {
    const parsed = new URL(url)
    return parsed.pathname + parsed.search || "/"
  } catch {
    return url
  }
}

export function hostOf(url: string): string {
  try {
    return new URL(url).host
  } catch {
    return url
  }
}
