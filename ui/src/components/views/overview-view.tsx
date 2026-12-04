import { HugeiconsIcon } from "@hugeicons/react"
import { Alert02Icon, ArrowRight01Icon } from "@hugeicons/core-free-icons"
import { Bar, BarChart, CartesianGrid, Cell, Pie, PieChart, XAxis, YAxis } from "recharts"

import { PriorityBadge, SeverityBadge } from "@/components/badges"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import { Progress } from "@/components/ui/progress"
import { Skeleton } from "@/components/ui/skeleton"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import type { Overview } from "@/lib/api"
import {
  formatBytes,
  formatDuration,
  formatNumber,
  formatPercent,
  humanize,
} from "@/lib/format"
import type { Route } from "@/lib/route"

function Kpi({ label, value, hint }: { label: string; value: string; hint: string }) {
  return (
    <Card size="sm">
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className="text-2xl font-semibold tracking-tight tabular-nums">
          {value}
        </CardTitle>
      </CardHeader>
      <CardContent className="text-muted-foreground">{hint}</CardContent>
    </Card>
  )
}

const STATUS_COLOR: Record<string, string> = {
  "2xx": "var(--chart-1)",
  "3xx": "var(--chart-2)",
  "4xx": "var(--chart-3)",
  "5xx": "var(--chart-4)",
}

/** The crawl's content kinds are keys; these are the ones a capital letter alone gets wrong. */
const KIND_LABEL: Record<string, string> = {
  html: "HTML",
  css: "CSS",
  javascript: "JavaScript",
  pdf: "PDF",
  xml: "XML",
}

/** Rows of label, count and a proportional bar: the breakdowns that have no natural axis. */
function Breakdown({
  counts,
  label = (key) => key,
}: {
  counts: Record<string, number>
  label?: (key: string) => string
}) {
  const rows = Object.entries(counts).sort((a, b) => b[1] - a[1])
  const total = rows.reduce((sum, [, count]) => sum + count, 0)
  return (
    <div className="flex flex-col gap-2.5">
      {rows.map(([key, count]) => (
        <div key={key} className="flex flex-col gap-1">
          <div className="flex items-baseline justify-between gap-2">
            <span className="truncate">{label(key)}</span>
            <span className="shrink-0 text-muted-foreground tabular-nums">
              {formatNumber(count)} · {formatPercent(count, total)}
            </span>
          </div>
          <Progress value={total === 0 ? 0 : (count / total) * 100} aria-label={label(key)} />
        </div>
      ))}
    </div>
  )
}

const depthConfig = { urls: { label: "URLs", color: "var(--chart-2)" } } satisfies ChartConfig

export function OverviewView({
  overview,
  onNavigate,
}: {
  overview: Overview | undefined
  onNavigate: (next: Partial<Route>) => void
}) {
  if (!overview) {
    return (
      <div className="grid gap-4 p-6 sm:grid-cols-2 lg:grid-cols-5">
        {Array.from({ length: 5 }, (_, index) => (
          <Skeleton key={index} className="h-24" />
        ))}
        <Skeleton className="h-72 sm:col-span-2 lg:col-span-5" />
      </div>
    )
  }

  const { meta } = overview
  const statuses = Object.entries(overview.statusBuckets).map(([bucket, count]) => ({
    bucket,
    count,
    fill: STATUS_COLOR[bucket] ?? "var(--chart-5)",
  }))
  const statusConfig = Object.fromEntries(
    statuses.map((status) => [status.bucket, { label: status.bucket, color: status.fill }])
  ) satisfies ChartConfig
  const depths = Object.entries(overview.depths)
    .map(([depth, urls]) => ({ depth: Number(depth), urls }))
    .sort((a, b) => a.depth - b.depth)
  const seconds = meta.durationMs / 1000
  const topIssues = overview.issues.slice(0, 8)

  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex flex-col gap-1">
        <h1 className="truncate text-lg font-semibold tracking-tight">{meta.name}</h1>
        <p className="truncate font-mono text-muted-foreground">
          {meta.startUrls.join(", ")} · {meta.mode.toLowerCase()} crawl
        </p>
      </div>

      {overview.errors.length > 0 && (
        <Alert variant="destructive">
          <HugeiconsIcon icon={Alert02Icon} strokeWidth={2} />
          <AlertTitle>
            {overview.errors.length === 1
              ? "One step of this crawl did not run"
              : `${overview.errors.length} steps of this crawl did not run`}
          </AlertTitle>
          <AlertDescription>
            <ul className="list-disc pl-4">
              {overview.errors.slice(0, 5).map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      )}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-5">
        <Kpi
          label="URLs crawled"
          value={formatNumber(overview.urls)}
          hint={`${formatNumber(meta.internalUrls)} internal · ${formatNumber(meta.externalUrls)} external`}
        />
        <Kpi
          label="Indexable"
          value={formatPercent(meta.indexableUrls, meta.internalUrls)}
          hint={`${formatNumber(meta.indexableUrls)} of ${formatNumber(meta.internalUrls)} internal URLs`}
        />
        <Kpi
          label="URLs with issues"
          value={formatNumber(overview.urlsWithIssues)}
          hint={`${overview.issues.length} different issues found`}
        />
        <Kpi
          label="Average response"
          value={overview.avgResponseMs === null ? "—" : `${overview.avgResponseMs} ms`}
          hint={`${formatBytes(meta.totalSizeBytes)} downloaded`}
        />
        <Kpi
          label="Crawl time"
          value={formatDuration(meta.durationMs)}
          hint={
            seconds > 0
              ? `${formatNumber(Math.round(overview.urls / seconds))} URLs per second`
              : "—"
          }
        />
      </div>

      <div className="grid gap-4 lg:grid-cols-4">
        <Card>
          <CardHeader>
            <CardTitle>Response codes</CardTitle>
            <CardDescription>Every URL requested</CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-3">
            <ChartContainer config={statusConfig} className="mx-auto aspect-square h-36">
              <PieChart>
                <ChartTooltip content={<ChartTooltipContent nameKey="bucket" hideLabel />} />
                <Pie
                  data={statuses}
                  dataKey="count"
                  nameKey="bucket"
                  innerRadius={42}
                  outerRadius={64}
                  strokeWidth={2}
                  isAnimationActive={false}
                >
                  {statuses.map((status) => (
                    <Cell key={status.bucket} fill={status.fill} />
                  ))}
                </Pie>
              </PieChart>
            </ChartContainer>
            <div className="flex flex-col gap-1">
              {statuses.map((status) => (
                <div key={status.bucket} className="flex items-center gap-2">
                  <span
                    aria-hidden
                    className="size-2 rounded-xs"
                    style={{ background: status.fill }}
                  />
                  <span className="flex-1">{status.bucket}</span>
                  <span className="text-muted-foreground tabular-nums">
                    {formatNumber(status.count)}
                  </span>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Indexability</CardTitle>
            <CardDescription>Why a URL can or cannot be indexed</CardDescription>
          </CardHeader>
          <CardContent>
            <Breakdown counts={overview.indexability} />
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Crawl depth</CardTitle>
            <CardDescription>Clicks from the start URL</CardDescription>
          </CardHeader>
          <CardContent>
            <ChartContainer config={depthConfig} className="aspect-auto h-52 w-full">
              <BarChart data={depths} margin={{ left: 0, right: 0, top: 8 }}>
                <CartesianGrid vertical={false} />
                <XAxis dataKey="depth" tickLine={false} axisLine={false} tickMargin={6} />
                <YAxis tickLine={false} axisLine={false} width={32} allowDecimals={false} />
                <ChartTooltip
                  cursor={false}
                  content={
                    <ChartTooltipContent labelFormatter={(depth) => `Depth ${depth}`} />
                  }
                />
                <Bar
                  dataKey="urls"
                  fill="var(--color-urls)"
                  radius={[3, 3, 0, 0]}
                  isAnimationActive={false}
                />
              </BarChart>
            </ChartContainer>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Content</CardTitle>
            <CardDescription>What the crawl found</CardDescription>
          </CardHeader>
          <CardContent>
            <Breakdown
              counts={overview.kinds}
              label={(kind) => KIND_LABEL[kind] ?? humanize(kind)}
            />
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Top issues</CardTitle>
          <CardDescription>The findings that affect the most URLs</CardDescription>
          <CardAction>
            <Button variant="outline" onClick={() => onNavigate({ view: "issues" })}>
              All {overview.issues.length} issues
              <HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} data-icon="inline-end" />
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Issue</TableHead>
                <TableHead>Type</TableHead>
                <TableHead>Priority</TableHead>
                <TableHead className="text-right">URLs</TableHead>
                <TableHead className="w-40">Share of crawl</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {topIssues.map((issue) => (
                <TableRow
                  key={issue.key}
                  className="cursor-pointer"
                  onClick={() =>
                    onNavigate({ view: "urls", tab: issue.tab, filter: issue.key, url: null })
                  }
                >
                  <TableCell className="font-medium">
                    <span className="text-muted-foreground">{issue.tabTitle}: </span>
                    {issue.label}
                  </TableCell>
                  <TableCell>
                    <SeverityBadge severity={issue.severity} />
                  </TableCell>
                  <TableCell>
                    <PriorityBadge priority={issue.priority} />
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatNumber(issue.count)}
                  </TableCell>
                  <TableCell>
                    <Progress value={issue.pct} aria-label={`${Math.round(issue.pct)}%`} />
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  )
}
