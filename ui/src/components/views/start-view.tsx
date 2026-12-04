import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"

import { CrawlModeToggle, CrawlTarget, StartStopButton } from "@/components/crawl-bar"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import type { CrawlControls } from "@/hooks/use-crawl-controls"
import { api, type SpecSummary } from "@/lib/api"
import { formatNumber, formatRelative, hostOf } from "@/lib/format"

/** What the window shows before there is a crawl: where to start one, and the saved ones. */
export function StartView({
  controls,
  spec,
  onShowCrawls,
}: {
  controls: CrawlControls
  spec: SpecSummary | undefined
  onShowCrawls: () => void
}) {
  const client = useQueryClient()
  const saved = useQuery({ queryKey: ["crawls"], queryFn: api.crawls })
  const load = useMutation({
    mutationFn: api.loadCrawl,
    onSuccess: () => client.invalidateQueries({ queryKey: ["progress"] }),
    onError: (error) => toast.error("Could not load the crawl", { description: error.message }),
  })
  const recent = saved.data?.crawls.slice(0, 5) ?? []

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-8 px-6 py-16">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-semibold tracking-tight">Crawl a website</h1>
        <p className="text-sm text-muted-foreground">
          Every page is fetched, analysed against the Spider&apos;s issue filters and laid out in
          its tabs. Enter a URL to start.
        </p>
      </div>

      <div className="flex flex-col gap-3">
        <div className="flex items-center gap-2">
          <CrawlTarget controls={controls} disabled={false} autoFocus />
          <StartStopButton controls={controls} progress={undefined} />
        </div>
        <div className="flex items-center gap-3 text-muted-foreground">
          <CrawlModeToggle controls={controls} disabled={false} />
          <span>
            {controls.mode === "spider"
              ? "Spider follows every link from the start URL."
              : "List requests only the URLs you paste."}
          </span>
        </div>
      </div>

      {spec && (
        <div className="flex flex-wrap gap-1.5">
          <Badge variant="secondary">{spec.issues} issue filters</Badge>
          <Badge variant="secondary">{spec.tabs} tabs</Badge>
          <Badge variant="secondary">{spec.reports} reports</Badge>
          <Badge variant="secondary">{spec.mcpTools} MCP tools</Badge>
        </div>
      )}

      {recent.length > 0 && (
        <Card>
          <CardHeader>
            <CardTitle>Recent crawls</CardTitle>
            <CardDescription>Saved in {saved.data?.store}</CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-1">
            {recent.map((crawl) => (
              <Button
                key={crawl.databaseId}
                variant="ghost"
                className="h-auto justify-between gap-4 py-2"
                disabled={load.isPending}
                onClick={() => load.mutate(crawl.databaseId)}
              >
                <span className="flex min-w-0 flex-col items-start">
                  <span className="truncate font-medium">{hostOf(crawl.startUrl)}</span>
                  <span className="truncate font-mono text-muted-foreground">
                    {crawl.startUrl}
                  </span>
                </span>
                <span className="shrink-0 text-right text-muted-foreground tabular-nums">
                  {formatNumber(crawl.urls)} URLs · {formatRelative(crawl.finishedAt)}
                </span>
              </Button>
            ))}
            {(saved.data?.crawls.length ?? 0) > recent.length && (
              <Button variant="link" className="self-start" onClick={onShowCrawls}>
                All {saved.data?.crawls.length} saved crawls
              </Button>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  )
}
