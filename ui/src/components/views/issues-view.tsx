import * as React from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { ArrowRight01Icon, Search01Icon } from "@hugeicons/core-free-icons"

import { PriorityBadge, SeverityBadge } from "@/components/badges"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@/components/ui/empty"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@/components/ui/input-group"
import { Skeleton } from "@/components/ui/skeleton"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { IssueRow, Overview } from "@/lib/api"
import { formatNumber } from "@/lib/format"
import type { Route } from "@/lib/route"

const PRIORITY_ORDER: Record<string, number> = { HIGH: 0, MEDIUM: 1, LOW: 2 }

const TYPES = [
  { value: "all", label: "All" },
  { value: "ISSUE", label: "Issues" },
  { value: "WARNING", label: "Warnings" },
  { value: "OPPORTUNITY", label: "Opportunities" },
]

function IssuePanel({
  issue,
  onNavigate,
}: {
  issue: IssueRow
  onNavigate: (next: Partial<Route>) => void
}) {
  const openUrls = (url: string | null) =>
    onNavigate({ view: "urls", tab: issue.tab, filter: issue.key, url })
  return (
    <Card className="sticky top-0">
      <CardHeader>
        <CardTitle className="text-sm">
          {issue.tabTitle}: {issue.label}
        </CardTitle>
        <CardDescription className="flex flex-wrap items-center gap-2">
          <SeverityBadge severity={issue.severity} />
          <PriorityBadge priority={issue.priority} />
          <span>
            {formatNumber(issue.count)} URLs · {issue.pct.toFixed(1)}% of the crawl
          </span>
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {issue.description && <p>{issue.description}</p>}
        {issue.tip && (
          <div className="flex flex-col gap-1">
            <h3 className="font-medium">How to fix</h3>
            <p className="text-muted-foreground">{issue.tip}</p>
          </div>
        )}
        {issue.examples.length > 0 && (
          <div className="flex flex-col gap-1">
            <h3 className="font-medium">Examples</h3>
            {issue.examples.map((url) => (
              <Button
                key={url}
                variant="link"
                className="h-auto justify-start p-0 font-mono"
                onClick={() => openUrls(url)}
              >
                <span className="truncate">{url}</span>
              </Button>
            ))}
          </div>
        )}
      </CardContent>
      <CardFooter>
        <Button onClick={() => openUrls(null)}>
          View the URLs in {issue.tabTitle}
          <HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} data-icon="inline-end" />
        </Button>
      </CardFooter>
    </Card>
  )
}

export function IssuesView({
  overview,
  onNavigate,
}: {
  overview: Overview | undefined
  onNavigate: (next: Partial<Route>) => void
}) {
  const [search, setSearch] = React.useState("")
  const [type, setType] = React.useState("all")
  const [selected, setSelected] = React.useState<string | null>(null)

  const issues = React.useMemo(() => {
    const needle = search.trim().toLowerCase()
    return (overview?.issues ?? [])
      .filter((issue) => type === "all" || issue.severity.toUpperCase() === type)
      .filter(
        (issue) =>
          needle === "" ||
          issue.label.toLowerCase().includes(needle) ||
          issue.tabTitle.toLowerCase().includes(needle)
      )
      .sort(
        (a, b) =>
          (PRIORITY_ORDER[a.priority.toUpperCase()] ?? 3) -
            (PRIORITY_ORDER[b.priority.toUpperCase()] ?? 3) || b.count - a.count
      )
  }, [overview, search, type])

  if (!overview) {
    return (
      <div className="flex flex-col gap-2 p-6">
        {Array.from({ length: 10 }, (_, index) => (
          <Skeleton key={index} className="h-7" />
        ))}
      </div>
    )
  }

  const current = issues.find((issue) => issue.key === selected) ?? issues[0]

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b p-2">
        <InputGroup className="max-w-xs">
          <InputGroupAddon>
            <HugeiconsIcon icon={Search01Icon} strokeWidth={2} />
          </InputGroupAddon>
          <InputGroupInput
            aria-label="Search issues"
            placeholder="Search issues"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </InputGroup>
        <ToggleGroup
          type="single"
          variant="outline"
          spacing={0}
          value={type}
          onValueChange={(next) => next && setType(next)}
        >
          {TYPES.map((option) => (
            <ToggleGroupItem key={option.value} value={option.value}>
              {option.label}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <span className="ml-auto text-muted-foreground tabular-nums">
          {issues.length} of {overview.issues.length} issues
        </span>
      </div>

      {issues.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>
              {overview.issues.length === 0 ? "No issues found" : "No issue matches"}
            </EmptyTitle>
            <EmptyDescription>
              {overview.issues.length === 0
                ? "None of the issue filters matched a URL in this crawl."
                : "Clear the search or pick another type."}
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <div className="grid min-h-0 flex-1 lg:grid-cols-[minmax(0,1fr)_24rem]">
          <Table containerClassName="min-h-0 overflow-auto">
            <TableHeader className="sticky top-0 z-10 bg-background">
              <TableRow>
                <TableHead>Issue</TableHead>
                <TableHead>Type</TableHead>
                <TableHead>Priority</TableHead>
                <TableHead className="text-right">URLs</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {issues.map((issue) => (
                <TableRow
                  key={issue.key}
                  data-state={issue.key === current?.key ? "selected" : undefined}
                  className="cursor-pointer"
                  onClick={() => setSelected(issue.key)}
                >
                  <TableCell className="font-medium">
                    <span className="font-normal text-muted-foreground">
                      {issue.tabTitle}:{" "}
                    </span>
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
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {current && (
            <div className="min-h-0 overflow-y-auto border-t p-3 lg:border-t-0 lg:border-l">
              <IssuePanel issue={current} onNavigate={onNavigate} />
            </div>
          )}
        </div>
      )}
    </div>
  )
}
