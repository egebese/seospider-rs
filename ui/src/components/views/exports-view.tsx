import * as React from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  Copy01Icon,
  Download04Icon,
  LinkSquare02Icon,
  Search01Icon,
} from "@hugeicons/core-free-icons"
import { useQuery } from "@tanstack/react-query"
import { toast } from "sonner"

import { Badge } from "@/components/ui/badge"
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { api, download, exportUrl, type ReportInfo } from "@/lib/api"
import { humanize } from "@/lib/format"
import { cn } from "@/lib/utils"

/** The registry's labels are message keys for some reports; those read better as their key. */
function reportLabel(report: ReportInfo): string {
  const isKey = /[_{]/.test(report.label) || report.label === report.label.toLowerCase()
  return isKey ? humanize(report.key) : report.label
}

function save(url: string) {
  toast.promise(download(url), {
    loading: "Exporting",
    success: (name) => `Saved ${name}`,
    error: (error: Error) => error.message,
  })
}

function SearchBox({
  label,
  value,
  onChange,
}: {
  label: string
  value: string
  onChange: (value: string) => void
}) {
  return (
    <InputGroup className="max-w-xs">
      <InputGroupAddon>
        <HugeiconsIcon icon={Search01Icon} strokeWidth={2} />
      </InputGroupAddon>
      <InputGroupInput
        aria-label={label}
        placeholder={label}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </InputGroup>
  )
}

function DownloadButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <Button variant="outline" size="sm" aria-label={`Download ${label}`} onClick={onClick}>
      <HugeiconsIcon icon={Download04Icon} strokeWidth={2} data-icon="inline-start" />
      Download
    </Button>
  )
}

function Reports({ reports, format }: { reports: ReportInfo[]; format: string }) {
  const [search, setSearch] = React.useState("")
  const needle = search.trim().toLowerCase()
  const shown = reports.filter(
    (report) =>
      needle === "" ||
      report.key.includes(needle) ||
      reportLabel(report).toLowerCase().includes(needle)
  )
  return (
    <div className="flex flex-col gap-3">
      <SearchBox label="Search reports" value={search} onChange={setSearch} />
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Report</TableHead>
            <TableHead>Name on the command line</TableHead>
            <TableHead className="w-0" />
          </TableRow>
        </TableHeader>
        <TableBody>
          {shown.map((report) => (
            <TableRow key={report.key}>
              <TableCell className="font-medium">{reportLabel(report)}</TableCell>
              <TableCell className="font-mono text-muted-foreground">{report.key}</TableCell>
              <TableCell className="text-right">
                {report.coverage === "unavailable" ? (
                  <Badge variant="secondary" title={report.note}>
                    Not a data report
                  </Badge>
                ) : (
                  <DownloadButton
                    label={reportLabel(report)}
                    onClick={() => save(exportUrl.report(report.key, format))}
                  />
                )}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}

const BULK_PAGE = 100

function BulkExports({ names, format }: { names: string[]; format: string }) {
  const [search, setSearch] = React.useState("")
  const needle = search.trim().toLowerCase().replace(/\s+/g, "_")
  const matching = names.filter((name) => needle === "" || name.includes(needle))
  const shown = matching.slice(0, BULK_PAGE)
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-3">
        <SearchBox label="Search bulk exports" value={search} onChange={setSearch} />
        <span className="text-muted-foreground tabular-nums">
          {matching.length > shown.length
            ? `First ${shown.length} of ${matching.length}; search to narrow`
            : `${matching.length} exports`}
        </span>
      </div>
      {shown.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>No bulk export matches</EmptyTitle>
            <EmptyDescription>Try part of a name, such as “inlinks” or “h1”.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Export</TableHead>
              <TableHead>Name on the command line</TableHead>
              <TableHead className="w-0" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {shown.map((name) => (
              <TableRow key={name}>
                <TableCell className="font-medium">{humanize(name)}</TableCell>
                <TableCell className="font-mono text-muted-foreground">{name}</TableCell>
                <TableCell className="text-right">
                  <DownloadButton
                    label={humanize(name)}
                    onClick={() => save(exportUrl.bulk(name, format))}
                  />
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </div>
  )
}

/** The two hand-offs that are not a table: the offline report and the brief for an AI agent. */
function Handoff({ version }: { version: number }) {
  const brief = useQuery({ queryKey: ["brief", version], queryFn: api.brief })
  const markdown = brief.data?.markdown ?? ""
  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <Card>
        <CardHeader>
          <CardTitle>Visual report</CardTitle>
          <CardDescription>
            One self-contained HTML file with every number of this crawl: the same document
            <span className="font-mono"> sf report </span>writes. It works offline and prints.
          </CardDescription>
        </CardHeader>
        <CardFooter>
          <Button asChild>
            <a href="/api/report.html" target="_blank" rel="noreferrer">
              <HugeiconsIcon icon={LinkSquare02Icon} strokeWidth={2} data-icon="inline-start" />
              Open the report
            </a>
          </Button>
        </CardFooter>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Agent brief</CardTitle>
          <CardDescription>
            The findings as Markdown, ordered by priority, with a prompt to paste into an AI
            agent.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {brief.isPending ? (
            <Skeleton className="h-64" />
          ) : (
            <pre className="max-h-64 overflow-auto rounded-md border bg-muted/40 p-3 font-mono whitespace-pre-wrap">
              {markdown}
            </pre>
          )}
        </CardContent>
        <CardFooter className="gap-2">
          <Button
            disabled={markdown === ""}
            onClick={() => {
              void navigator.clipboard.writeText(markdown)
              toast.success("Brief copied")
            }}
          >
            <HugeiconsIcon icon={Copy01Icon} strokeWidth={2} data-icon="inline-start" />
            Copy
          </Button>
          <Button
            variant="outline"
            disabled={markdown === ""}
            onClick={() => {
              const href = URL.createObjectURL(new Blob([markdown], { type: "text/markdown" }))
              const link = document.createElement("a")
              link.href = href
              link.download = "brief.md"
              link.click()
              URL.revokeObjectURL(href)
            }}
          >
            <HugeiconsIcon icon={Download04Icon} strokeWidth={2} data-icon="inline-start" />
            brief.md
          </Button>
        </CardFooter>
      </Card>
    </div>
  )
}

export function ExportsView({ version }: { version: number }) {
  const catalog = useQuery({ queryKey: ["exports"], queryFn: api.exports, staleTime: Infinity })
  const [format, setFormat] = React.useState("csv")
  const [section, setSection] = React.useState("reports")

  if (!catalog.data) {
    return (
      <div className="flex flex-col gap-2 p-6">
        {Array.from({ length: 10 }, (_, index) => (
          <Skeleton key={index} className="h-7" />
        ))}
      </div>
    )
  }

  return (
    <Tabs value={section} onValueChange={setSection} className="gap-4 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <TabsList>
          <TabsTrigger value="reports">
            Reports <Badge variant="secondary">{catalog.data.reports.length}</Badge>
          </TabsTrigger>
          <TabsTrigger value="bulk">
            Bulk exports <Badge variant="secondary">{catalog.data.bulk.length}</Badge>
          </TabsTrigger>
          <TabsTrigger value="handoff">Report and brief</TabsTrigger>
        </TabsList>
        {/* The report and the brief have one format each; the choice is for the tables. */}
        <div className={cn("flex items-center gap-2", section === "handoff" && "invisible")}>
          <span className="text-muted-foreground">Format</span>
          <ToggleGroup
            type="single"
            variant="outline"
            spacing={0}
            value={format}
            onValueChange={(next) => next && setFormat(next)}
          >
            {catalog.data.formats.map((option) => (
              <ToggleGroupItem key={option} value={option}>
                {option.toUpperCase()}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </div>
      </div>
      <TabsContent value="reports">
        <Reports reports={catalog.data.reports} format={format} />
      </TabsContent>
      <TabsContent value="bulk">
        <BulkExports names={catalog.data.bulk} format={format} />
      </TabsContent>
      <TabsContent value="handoff">
        <Handoff version={version} />
      </TabsContent>
    </Tabs>
  )
}
