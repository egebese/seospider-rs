import { HugeiconsIcon } from "@hugeicons/react"
import {
  Cancel01Icon,
  Copy01Icon,
  LinkSquare02Icon,
} from "@hugeicons/core-free-icons"
import { toast } from "sonner"

import {
  IndexabilityBadge,
  PriorityBadge,
  SeverityBadge,
  StatusBadge,
} from "@/components/badges"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@/components/ui/empty"
import { Separator } from "@/components/ui/separator"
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
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { usePage } from "@/hooks/use-crawl"
import type { LinkRow, PageDetail } from "@/lib/api"
import { formatBytes, formatNumber } from "@/lib/format"
import type { Route } from "@/lib/route"

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-[8rem_1fr] gap-3 py-1.5">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words">{children}</dd>
    </div>
  )
}

/** A value the page may have several of, or none; none is said, not left blank. */
function Values({ values, mono }: { values: string[]; mono?: boolean }) {
  if (values.length === 0) return <span className="text-muted-foreground">Missing</span>
  return (
    <div className="flex flex-col gap-1">
      {values.map((value, index) => (
        <span key={index} className={mono ? "font-mono" : undefined}>
          {value}
          <span className="ml-2 text-muted-foreground tabular-nums">{value.length}</span>
        </span>
      ))}
    </div>
  )
}

function Summary({ page }: { page: PageDetail }) {
  const html = page.content_kind.toLowerCase() === "html"
  return (
    <dl className="flex flex-col divide-y">
      <Row label="Indexability">
        <span className="flex flex-wrap items-center gap-2">
          <IndexabilityBadge value={page.indexability} />
          {page.indexability_status}
        </span>
      </Row>
      {page.redirect_url && (
        <Row label="Redirects to">
          <span className="font-mono">{page.redirect_url}</span>
        </Row>
      )}
      {html && (
        <>
          <Row label="Title">
            <Values values={page.titles} />
          </Row>
          <Row label="Meta description">
            <Values values={page.meta_descriptions} />
          </Row>
          <Row label="H1">
            <Values values={page.h1} />
          </Row>
          <Row label="Canonical">
            <Values values={page.canonical} mono />
          </Row>
          {page.meta_robots.length > 0 && (
            <Row label="Meta robots">{page.meta_robots.join(", ")}</Row>
          )}
          <Row label="Words">
            {page.word_count === null ? "—" : formatNumber(page.word_count)}
          </Row>
        </>
      )}
      <Row label="Content type">{page.content_type ?? "—"}</Row>
      <Row label="Size">
        {page.content_length === null ? "—" : formatBytes(page.content_length)}
      </Row>
      <Row label="Response time">
        {page.response_time_ms === null ? "—" : `${page.response_time_ms} ms`}
      </Row>
      <Row label="Crawl depth">{page.crawl_depth}</Row>
      <Row label="Links">
        {formatNumber(page.unique_inlinks)} unique in · {formatNumber(page.unique_outlinks)}{" "}
        unique out · {formatNumber(page.external_outlinks)} external
      </Row>
      {page.structured_data_types.length > 0 && (
        <Row label="Structured data">
          <span className="flex flex-wrap gap-1">
            {page.structured_data_types.map((type) => (
              <Badge key={type} variant="secondary">
                {type}
              </Badge>
            ))}
          </span>
        </Row>
      )}
      {page.screenshot && (
        <Row label="Rendered">
          <img
            src={`data:image/png;base64,${page.screenshot}`}
            alt="The page as rendered by headless Chrome"
            className="max-h-96 rounded-md border"
          />
        </Row>
      )}
    </dl>
  )
}

function Nothing({ title, description }: { title: string; description: string }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyTitle>{title}</EmptyTitle>
        <EmptyDescription>{description}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  )
}

function Issues({ page }: { page: PageDetail }) {
  if (page.issue_details.length === 0) {
    return <Nothing title="No issues" description="No issue filter matches this URL." />
  }
  return (
    <div className="flex flex-col gap-4">
      {page.issue_details.map((issue, index) => (
        <div key={issue.key} className="flex flex-col gap-1.5">
          {index > 0 && <Separator className="mb-2.5" />}
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-medium">
              {issue.tab_title}: {issue.label}
            </span>
            <SeverityBadge severity={issue.severity} />
            <PriorityBadge priority={issue.priority} />
          </div>
          <p className="text-muted-foreground">{issue.description}</p>
          {issue.tip && <p>{issue.tip}</p>}
        </div>
      ))}
    </div>
  )
}

function Links({
  links,
  side,
  onOpen,
}: {
  links: { total: number; rows: LinkRow[] }
  /** Which end of the link is the other page. */
  side: "from" | "to"
  onOpen: (url: string) => void
}) {
  if (links.total === 0) {
    return (
      <Nothing
        title={side === "from" ? "No inlinks" : "No outlinks"}
        description={
          side === "from"
            ? "Nothing in this crawl links to this URL."
            : "This URL links to nothing the crawl recorded."
        }
      />
    )
  }
  return (
    <div className="flex flex-col gap-2">
      {links.total > links.rows.length && (
        <p className="text-muted-foreground">
          Showing the first {formatNumber(links.rows.length)} of {formatNumber(links.total)}. The
          bulk export has them all.
        </p>
      )}
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>{side === "from" ? "From" : "To"}</TableHead>
            <TableHead>Anchor</TableHead>
            <TableHead>Type</TableHead>
            <TableHead>Follow</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {links.rows.map((link, index) => (
            <TableRow key={index}>
              <TableCell className="max-w-64 truncate font-mono">
                <Button
                  variant="link"
                  className="h-auto p-0 font-mono"
                  onClick={() => onOpen(link[side])}
                >
                  <span className="truncate">{link[side]}</span>
                </Button>
              </TableCell>
              <TableCell className="max-w-40 truncate">{link.anchor ?? link.alt ?? ""}</TableCell>
              <TableCell>{link.type}</TableCell>
              <TableCell>
                <Badge variant={link.follow ? "secondary" : "warning"}>
                  {link.follow ? "Follow" : "Nofollow"}
                </Badge>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}

function Images({ page }: { page: PageDetail }) {
  if (page.images.length === 0) {
    return <Nothing title="No images" description="This URL embeds no image." />
  }
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>Source</TableHead>
          <TableHead>Alt text</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {page.images.map((image, index) => (
          <TableRow key={index}>
            <TableCell className="max-w-64 truncate font-mono">{image.src}</TableCell>
            <TableCell className="max-w-56 truncate">
              {image.alt === null ? (
                <Badge variant="warning">Missing</Badge>
              ) : image.alt === "" ? (
                <Badge variant="secondary">Empty</Badge>
              ) : (
                image.alt
              )}
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}

function Fields({ page }: { page: PageDetail }) {
  return (
    <dl className="flex flex-col divide-y">
      {page.fields.map(([column, value]) => (
        <Row key={column} label={column}>
          {value}
        </Row>
      ))}
    </dl>
  )
}

/** Everything the crawl knows about one URL. */
export function UrlDetail({
  version,
  url,
  onNavigate,
  onClose,
}: {
  version: number
  url: string
  onNavigate: (next: Partial<Route>) => void
  onClose: () => void
}) {
  const { data: page, error, isPending } = usePage(version, url)
  const open = (next: string) => onNavigate({ url: next })

  return (
    <div className="flex h-full min-w-0 flex-col">
      <div className="flex shrink-0 items-start gap-2 border-b p-3">
        <div className="flex min-w-0 flex-1 flex-col gap-1.5">
          <div className="flex items-center gap-2">
            {page && <StatusBadge code={page.status_code} />}
            <span className="text-muted-foreground">{page?.status}</span>
          </div>
          <span className="font-mono break-all">{url}</span>
        </div>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Copy URL"
              onClick={() => {
                void navigator.clipboard.writeText(url)
                toast.success("URL copied")
              }}
            >
              <HugeiconsIcon icon={Copy01Icon} strokeWidth={2} />
            </Button>
          </TooltipTrigger>
          <TooltipContent>Copy URL</TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button variant="ghost" size="icon-sm" asChild>
              <a href={url} target="_blank" rel="noreferrer" aria-label="Open URL in a new tab">
                <HugeiconsIcon icon={LinkSquare02Icon} strokeWidth={2} />
              </a>
            </Button>
          </TooltipTrigger>
          <TooltipContent>Open in a new tab</TooltipContent>
        </Tooltip>
        <Button variant="ghost" size="icon-sm" aria-label="Close details" onClick={onClose}>
          <HugeiconsIcon icon={Cancel01Icon} strokeWidth={2} />
        </Button>
      </div>

      {error ? (
        <div className="p-3">
          <Alert>
            <AlertTitle>No page record for this row</AlertTitle>
            <AlertDescription>
              {error.message}. Sitemap files and URLs that were only linked to, never requested,
              have no detail.
            </AlertDescription>
          </Alert>
        </div>
      ) : isPending || !page ? (
        <div className="flex flex-col gap-2 p-3">
          {Array.from({ length: 8 }, (_, index) => (
            <Skeleton key={index} className="h-5" />
          ))}
        </div>
      ) : (
        <Tabs defaultValue="summary" className="min-h-0 flex-1 gap-0">
          <div className="shrink-0 overflow-x-auto border-b px-3 py-2">
            <TabsList>
              <TabsTrigger value="summary">Summary</TabsTrigger>
              <TabsTrigger value="issues">
                Issues
                <Badge variant={page.issue_details.length > 0 ? "warning" : "secondary"}>
                  {page.issue_details.length}
                </Badge>
              </TabsTrigger>
              <TabsTrigger value="inlinks">
                Inlinks <Badge variant="secondary">{formatNumber(page.inlinks.total)}</Badge>
              </TabsTrigger>
              <TabsTrigger value="outlinks">
                Outlinks <Badge variant="secondary">{formatNumber(page.outlinks.total)}</Badge>
              </TabsTrigger>
              <TabsTrigger value="images">
                Images <Badge variant="secondary">{page.images.length}</Badge>
              </TabsTrigger>
              <TabsTrigger value="fields">All fields</TabsTrigger>
            </TabsList>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto p-3">
            <TabsContent value="summary">
              <Summary page={page} />
            </TabsContent>
            <TabsContent value="issues">
              <Issues page={page} />
            </TabsContent>
            <TabsContent value="inlinks">
              <Links links={page.inlinks} side="from" onOpen={open} />
            </TabsContent>
            <TabsContent value="outlinks">
              <Links links={page.outlinks} side="to" onOpen={open} />
            </TabsContent>
            <TabsContent value="images">
              <Images page={page} />
            </TabsContent>
            <TabsContent value="fields">
              <Fields page={page} />
            </TabsContent>
          </div>
        </Tabs>
      )}
    </div>
  )
}
