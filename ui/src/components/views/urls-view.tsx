import * as React from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  ArrowDown01Icon,
  ArrowLeft01Icon,
  ArrowRight01Icon,
  ArrowUp01Icon,
  Download04Icon,
  Search01Icon,
} from "@hugeicons/core-free-icons"
import { toast } from "sonner"

import { IndexabilityBadge, StatusBadge } from "@/components/badges"
import { UrlDetail } from "@/components/url-detail"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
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
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { useGrid } from "@/hooks/use-crawl"
import { download, exportUrl, type Grid, type TabView } from "@/lib/api"
import { formatNumber } from "@/lib/format"
import type { Route } from "@/lib/route"
import { cn } from "@/lib/utils"

const PAGE_SIZES = [100, 200, 500]
const FORMATS = ["csv", "xlsx", "json", "ndjson"]
const NUMERIC = /^-?\d+(\.\d+)?%?$/

/** The tab's filters with their counts; the ones that select nothing are kept but dimmed. */
function FilterRail({
  tabs,
  route,
  onNavigate,
}: {
  tabs: TabView[]
  route: Route
  onNavigate: (next: Partial<Route>) => void
}) {
  const tab = tabs.find((candidate) => candidate.key === route.tab)
  return (
    <aside className="flex w-60 shrink-0 flex-col border-r">
      <div className="border-b p-2">
        <Select
          value={route.tab}
          onValueChange={(next) => onNavigate({ tab: next, filter: "all" })}
        >
          <SelectTrigger className="w-full" aria-label="Tab">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectGroup>
              {tabs.map((candidate) => (
                <SelectItem key={candidate.key} value={candidate.key}>
                  {candidate.label}
                </SelectItem>
              ))}
            </SelectGroup>
          </SelectContent>
        </Select>
      </div>
      <nav className="flex min-h-0 flex-1 flex-col gap-px overflow-y-auto p-2" aria-label="Filters">
        {tab?.filters.map((filter) => {
          const active = filter.key === route.filter || filter.id === route.filter
          return (
            <Button
              key={filter.key}
              variant={active ? "secondary" : "ghost"}
              aria-current={active ? "true" : undefined}
              className={cn(
                "h-auto min-h-7 justify-between gap-2 py-1 text-left font-normal whitespace-normal",
                filter.count === 0 && !active && "text-muted-foreground"
              )}
              onClick={() => onNavigate({ filter: filter.key })}
            >
              <span className="min-w-0 flex-1">{filter.label}</span>
              <span className="shrink-0 tabular-nums text-muted-foreground">
                {formatNumber(filter.count)}
              </span>
            </Button>
          )
        })}
      </nav>
    </aside>
  )
}

function GridCell({ column, value }: { column: string; value: string }) {
  if (value === "") return null
  if (column === "Status Code") return <StatusBadge code={value} />
  if (column === "Indexability") return <IndexabilityBadge value={value} />
  return value
}

function DataGrid({
  grid,
  sort,
  desc,
  onSort,
  selected,
  onSelect,
}: {
  grid: Grid
  sort: number | null
  desc: boolean
  onSort: (column: number) => void
  selected: string | null
  onSelect: (address: string) => void
}) {
  const addressColumn = grid.columns.indexOf("Address")
  // A column is right-aligned when everything on this page of it is a number.
  const numeric = React.useMemo(
    () =>
      grid.columns.map((_, index) => {
        const cells = grid.rows.map((row) => row[index]).filter((cell) => cell !== "")
        return cells.length > 0 && cells.every((cell) => NUMERIC.test(cell))
      }),
    [grid]
  )

  return (
    <Table containerClassName="min-h-0 flex-1 overflow-auto" className="border-separate border-spacing-0">
      <TableHeader className="sticky top-0 z-10 bg-background">
        <TableRow>
          {grid.columns.map((column, index) => (
            <TableHead
              key={column}
              aria-sort={sort === index ? (desc ? "descending" : "ascending") : "none"}
              className={cn(
                "border-b p-0",
                index === addressColumn && "sticky left-0 z-10 bg-background"
              )}
            >
              <Button
                variant="ghost"
                size="sm"
                className={cn(
                  "w-full rounded-none px-2 font-medium",
                  numeric[index] ? "justify-end" : "justify-start"
                )}
                onClick={() => onSort(index)}
              >
                {column}
                {sort === index && (
                  <HugeiconsIcon
                    icon={desc ? ArrowDown01Icon : ArrowUp01Icon}
                    strokeWidth={2}
                    data-icon="inline-end"
                  />
                )}
              </Button>
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {grid.rows.map((row, rowIndex) => {
          const address = row[addressColumn] ?? ""
          const active = address !== "" && address === selected
          return (
            <TableRow
              key={`${address}-${rowIndex}`}
              data-state={active ? "selected" : undefined}
              className="group/row cursor-pointer"
              onClick={() => address && onSelect(address)}
            >
              {row.map((value, index) => (
                <TableCell
                  key={index}
                  title={value.length > 40 ? value : undefined}
                  className={cn(
                    "max-w-96 truncate border-b px-2 py-1.5",
                    numeric[index] && "text-right tabular-nums",
                    index === addressColumn &&
                      "sticky left-0 max-w-[28rem] bg-background font-mono group-hover/row:bg-muted group-data-[state=selected]/row:bg-muted"
                  )}
                >
                  <GridCell column={grid.columns[index]} value={value} />
                </TableCell>
              ))}
            </TableRow>
          )
        })}
      </TableBody>
    </Table>
  )
}

export function UrlsView({
  version,
  tabs,
  route,
  onNavigate,
}: {
  version: number
  tabs: TabView[]
  route: Route
  onNavigate: (next: Partial<Route>) => void
}) {
  const [typed, setTyped] = React.useState("")
  const [search, setSearch] = React.useState("")
  const [sort, setSort] = React.useState<number | null>(null)
  const [desc, setDesc] = React.useState(false)
  const [offset, setOffset] = React.useState(0)
  const [limit, setLimit] = React.useState(PAGE_SIZES[1])

  // Typing filters the grid, but only once the typing pauses.
  React.useEffect(() => {
    const timer = window.setTimeout(() => {
      setSearch(typed.trim())
      setOffset(0)
    }, 200)
    return () => window.clearTimeout(timer)
  }, [typed])

  // Another tab or filter is another table: its columns differ, so the sort and page go.
  const [rowsOf, setRowsOf] = React.useState(`${route.tab}/${route.filter}`)
  if (rowsOf !== `${route.tab}/${route.filter}`) {
    setRowsOf(`${route.tab}/${route.filter}`)
    setSort(null)
    setDesc(false)
    setOffset(0)
  }

  const query = useGrid(version, {
    tab: route.tab,
    filter: route.filter,
    search,
    sort,
    desc,
    offset,
    limit,
  })
  const grid = query.data
  const tab = tabs.find((candidate) => candidate.key === route.tab)

  const onSort = (column: number) => {
    if (sort !== column) {
      setSort(column)
      setDesc(false)
    } else if (!desc) {
      setDesc(true)
    } else {
      setSort(null)
      setDesc(false)
    }
    setOffset(0)
  }

  const exportAs = (format: string) =>
    toast.promise(download(exportUrl.tab(route.tab, route.filter, format)), {
      loading: "Exporting",
      success: (name) => `Saved ${name}`,
      error: (error: Error) => error.message,
    })

  const last = grid ? Math.min(grid.offset + grid.rows.length, grid.count) : 0

  const table = (
    <div className="flex h-full min-w-0 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b p-2">
        <InputGroup className="max-w-xs">
          <InputGroupAddon>
            <HugeiconsIcon icon={Search01Icon} strokeWidth={2} />
          </InputGroupAddon>
          <InputGroupInput
            aria-label="Search rows"
            placeholder="Search these rows"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
        </InputGroup>
        <span className="shrink-0 whitespace-nowrap text-muted-foreground tabular-nums">
          {grid
            ? search
              ? `${formatNumber(grid.count)} of ${formatNumber(grid.total)}`
              : `${formatNumber(grid.total)} ${grid.total === 1 ? "row" : "rows"}`
            : ""}
        </span>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline" className="ml-auto" disabled={!grid || grid.total === 0}>
              <HugeiconsIcon icon={Download04Icon} strokeWidth={2} data-icon="inline-start" />
              Export
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuGroup>
              <DropdownMenuLabel>
                {tab?.label ?? route.tab} · all {grid ? formatNumber(grid.total) : ""} rows
              </DropdownMenuLabel>
              {FORMATS.map((format) => (
                <DropdownMenuItem key={format} onSelect={() => exportAs(format)}>
                  {format.toUpperCase()}
                </DropdownMenuItem>
              ))}
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      {grid?.error ? (
        <div className="p-4">
          <Alert variant="destructive">
            <AlertTitle>These rows cannot be shown</AlertTitle>
            <AlertDescription>{grid.error}</AlertDescription>
          </Alert>
        </div>
      ) : !grid ? (
        <div className="flex flex-col gap-2 p-3">
          {Array.from({ length: 12 }, (_, index) => (
            <Skeleton key={index} className="h-6" />
          ))}
        </div>
      ) : grid.rows.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>{search ? "No row matches the search" : "Nothing in this filter"}</EmptyTitle>
            <EmptyDescription>
              {search
                ? "The search looks at every column of the rows in this filter."
                : "No URL in this crawl falls under it."}
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <DataGrid
          grid={grid}
          sort={sort}
          desc={desc}
          onSort={onSort}
          selected={route.url}
          onSelect={(address) => onNavigate({ url: address })}
        />
      )}

      {grid && grid.count > 0 && (
        <div className="flex shrink-0 items-center justify-end gap-2 border-t p-2 tabular-nums">
          <span className="mr-auto text-muted-foreground">
            {formatNumber(grid.offset + 1)}–{formatNumber(last)} of {formatNumber(grid.count)}
          </span>
          <Select
            value={String(limit)}
            onValueChange={(next) => {
              setLimit(Number(next))
              setOffset(0)
            }}
          >
            <SelectTrigger size="sm" aria-label="Rows per page">
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              <SelectGroup>
                {PAGE_SIZES.map((size) => (
                  <SelectItem key={size} value={String(size)}>
                    {size} per page
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="Previous page"
            disabled={grid.offset === 0}
            onClick={() => setOffset(Math.max(0, grid.offset - limit))}
          >
            <HugeiconsIcon icon={ArrowLeft01Icon} strokeWidth={2} />
          </Button>
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="Next page"
            disabled={last >= grid.count}
            onClick={() => setOffset(grid.offset + limit)}
          >
            <HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} />
          </Button>
        </div>
      )}
    </div>
  )

  return (
    <div className="flex h-full min-h-0">
      <FilterRail tabs={tabs} route={route} onNavigate={onNavigate} />
      {/* Keyed by whether the panel is open, so opening it lays both out at their defaults
          rather than squeezing the new panel into what the grid left over. */}
      <ResizablePanelGroup
        key={route.url ? "split" : "grid"}
        orientation="horizontal"
        className="min-w-0 flex-1"
      >
        <ResizablePanel id="grid" defaultSize={route.url ? "55%" : "100%"} minSize="30%">
          {table}
        </ResizablePanel>
        {route.url && (
          <>
            <ResizableHandle withHandle />
            <ResizablePanel id="detail" defaultSize="45%" minSize="25%">
              <UrlDetail
                version={version}
                url={route.url}
                onNavigate={onNavigate}
                onClose={() => onNavigate({ url: null })}
              />
            </ResizablePanel>
          </>
        )}
      </ResizablePanelGroup>
    </div>
  )
}
