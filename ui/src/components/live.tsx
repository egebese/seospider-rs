import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts"

import {
  Card,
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
import { Progress as ProgressBar } from "@/components/ui/progress"
import { Spinner } from "@/components/ui/spinner"
import type { Throughput } from "@/hooks/use-crawl"
import type { Progress } from "@/lib/api"
import { formatClock, formatNumber } from "@/lib/format"

/** Share of the URLs discovered so far that have been crawled. The total grows as links are found. */
function completion(progress: Progress): number {
  const known = progress.done + progress.queued + progress.in_flight
  return known === 0 ? 0 : (progress.done / known) * 100
}

/** The line under the header while a crawl runs, on every view. */
export function ProgressStrip({
  progress,
  throughput,
}: {
  progress: Progress
  throughput: Throughput
}) {
  return (
    <div className="relative flex h-8 shrink-0 items-center gap-3 border-b bg-muted/40 px-3 tabular-nums">
      <Spinner className="size-3" />
      <span className="font-medium">{progress.phase || "Starting"}</span>
      <span>{formatNumber(progress.done)} crawled</span>
      <span className="text-muted-foreground">{formatNumber(progress.queued)} queued</span>
      <span className="text-muted-foreground">{Math.round(throughput.rate)} URLs/s</span>
      <span className="text-muted-foreground">{formatClock(progress.elapsed_ms)}</span>
      <span className="min-w-0 flex-1 truncate text-right font-mono text-muted-foreground">
        {progress.current}
      </span>
      <ProgressBar
        value={completion(progress)}
        aria-label="Crawl progress"
        className="absolute inset-x-0 -bottom-px h-0.5 rounded-none bg-transparent"
      />
    </div>
  )
}

const chartConfig = {
  rate: { label: "URLs/s", color: "var(--chart-1)" },
} satisfies ChartConfig

function Counter({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-muted-foreground">{label}</span>
      <span className="text-2xl font-semibold tracking-tight tabular-nums">{value}</span>
    </div>
  )
}

/** The whole view while the first crawl of a session runs: counters and a live speed chart. */
export function LiveView({
  progress,
  throughput,
}: {
  progress: Progress
  throughput: Throughput
}) {
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-4 p-6">
      <Card>
        <CardHeader>
          <CardTitle>Crawling {progress.start_url}</CardTitle>
          <CardDescription className="truncate font-mono">
            {progress.current || progress.phase || "Starting"}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-6">
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-5">
            <Counter label="Crawled" value={formatNumber(progress.done)} />
            <Counter label="Queued" value={formatNumber(progress.queued)} />
            <Counter label="In flight" value={formatNumber(progress.in_flight)} />
            <Counter label="URLs / second" value={formatNumber(Math.round(throughput.rate))} />
            <Counter label="Elapsed" value={formatClock(progress.elapsed_ms)} />
          </div>
          <ProgressBar value={completion(progress)} aria-label="Crawl progress" />
          <ChartContainer config={chartConfig} className="aspect-auto h-56 w-full">
            <AreaChart data={throughput.history} margin={{ left: 0, right: 8, top: 8 }}>
              <defs>
                <linearGradient id="rate-fill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--color-rate)" stopOpacity={0.35} />
                  <stop offset="95%" stopColor="var(--color-rate)" stopOpacity={0.02} />
                </linearGradient>
              </defs>
              <CartesianGrid vertical={false} />
              <XAxis
                dataKey="t"
                type="number"
                domain={["dataMin", "dataMax"]}
                tickLine={false}
                axisLine={false}
                tickMargin={8}
                tickFormatter={(t: number) => `${Math.round(t / 1000)}s`}
              />
              <YAxis tickLine={false} axisLine={false} width={36} allowDecimals={false} />
              <ChartTooltip
                content={
                  <ChartTooltipContent
                    labelFormatter={(_, payload) =>
                      formatClock(Number(payload?.[0]?.payload?.t ?? 0))
                    }
                  />
                }
              />
              <Area
                dataKey="rate"
                type="monotone"
                stroke="var(--color-rate)"
                strokeWidth={1.5}
                fill="url(#rate-fill)"
                isAnimationActive={false}
              />
            </AreaChart>
          </ChartContainer>
        </CardContent>
      </Card>
    </div>
  )
}
