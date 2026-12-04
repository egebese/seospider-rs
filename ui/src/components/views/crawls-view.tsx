import * as React from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  Delete02Icon,
  FloppyDiskIcon,
  FolderOpenIcon,
} from "@hugeicons/core-free-icons"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@/components/ui/empty"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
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
import { api, type SavedCrawl } from "@/lib/api"
import { formatNumber, formatRelative } from "@/lib/format"

/** The crawl database: load a saved crawl, save the one on screen, or open a crawl file. */
export function CrawlsView({
  hasCrawl,
  running,
  onLoaded,
}: {
  hasCrawl: boolean
  running: boolean
  onLoaded: () => void
}) {
  const client = useQueryClient()
  const saved = useQuery({ queryKey: ["crawls"], queryFn: api.crawls })
  const [path, setPath] = React.useState("")
  const [deleting, setDeleting] = React.useState<SavedCrawl | null>(null)

  const shown = () => {
    void client.invalidateQueries({ queryKey: ["progress"] })
    onLoaded()
  }
  const load = useMutation({
    mutationFn: api.loadCrawl,
    onSuccess: shown,
    onError: (error) => toast.error("Could not load the crawl", { description: error.message }),
  })
  const open = useMutation({
    mutationFn: api.open,
    onSuccess: shown,
    onError: (error) => toast.error("Could not open the file", { description: error.message }),
  })
  const save = useMutation({
    mutationFn: api.saveCrawl,
    onSuccess: (result) => {
      toast.success(`Saved as crawl ${result.databaseId}`)
      void client.invalidateQueries({ queryKey: ["crawls"] })
    },
    onError: (error) => toast.error("Could not save the crawl", { description: error.message }),
  })
  const remove = useMutation({
    mutationFn: api.deleteCrawl,
    onSuccess: () => client.invalidateQueries({ queryKey: ["crawls"] }),
    onError: (error) => toast.error("Could not delete the crawl", { description: error.message }),
  })

  const crawls = saved.data?.crawls ?? []

  return (
    <div className="flex flex-col gap-4 p-6">
      <div className="flex flex-col gap-1">
        <h1 className="text-lg font-semibold tracking-tight">Saved crawls</h1>
        <p className="text-muted-foreground">
          {saved.data ? (
            <>
              Stored in <span className="font-mono">{saved.data.store}</span>, shared with the
              command line and the MCP server.
            </>
          ) : (
            "The crawl database shared with the command line and the MCP server."
          )}
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <Button disabled={!hasCrawl || running || save.isPending} onClick={() => save.mutate()}>
          <HugeiconsIcon icon={FloppyDiskIcon} strokeWidth={2} data-icon="inline-start" />
          Save the current crawl
        </Button>
        <InputGroup className="max-w-xl flex-1">
          <InputGroupAddon>
            <HugeiconsIcon icon={FolderOpenIcon} strokeWidth={2} />
          </InputGroupAddon>
          <InputGroupInput
            aria-label="Path of a crawl file"
            placeholder="/path/to/crawl.json.gz"
            className="font-mono"
            spellCheck={false}
            value={path}
            onChange={(event) => setPath(event.target.value)}
            onKeyDown={(event) =>
              event.key === "Enter" && path.trim() && open.mutate(path.trim())
            }
          />
          <InputGroupAddon align="inline-end">
            <InputGroupButton
              disabled={path.trim() === "" || running || open.isPending}
              onClick={() => open.mutate(path.trim())}
            >
              Open file
            </InputGroupButton>
          </InputGroupAddon>
        </InputGroup>
      </div>

      {saved.isPending ? (
        <div className="flex flex-col gap-2">
          {Array.from({ length: 6 }, (_, index) => (
            <Skeleton key={index} className="h-7" />
          ))}
        </div>
      ) : saved.error ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>The crawl database could not be read</EmptyTitle>
            <EmptyDescription>{saved.error.message}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : crawls.length === 0 ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyTitle>No saved crawls</EmptyTitle>
            <EmptyDescription>
              A crawl lives in memory until it is saved. Save the current one, or run
              <span className="font-mono"> sf --crawl … --save-crawl</span>.
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead className="w-0">Id</TableHead>
              <TableHead>Crawl</TableHead>
              <TableHead>Mode</TableHead>
              <TableHead className="text-right">URLs</TableHead>
              <TableHead className="text-right">Issues</TableHead>
              <TableHead>Finished</TableHead>
              <TableHead className="w-0" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {crawls.map((crawl) => (
              <TableRow key={crawl.databaseId}>
                <TableCell className="text-muted-foreground tabular-nums">
                  {crawl.databaseId}
                </TableCell>
                <TableCell>
                  <div className="flex min-w-0 flex-col">
                    <span className="font-medium">{crawl.name}</span>
                    <span className="max-w-96 truncate font-mono text-muted-foreground">
                      {crawl.startUrl}
                    </span>
                  </div>
                </TableCell>
                <TableCell>
                  <Badge variant="secondary">{crawl.mode.toLowerCase()}</Badge>
                </TableCell>
                <TableCell className="text-right tabular-nums">
                  {formatNumber(crawl.urls)}
                </TableCell>
                <TableCell className="text-right tabular-nums">
                  {formatNumber(crawl.issues)}
                </TableCell>
                <TableCell className="text-muted-foreground" title={crawl.finishedAt}>
                  {formatRelative(crawl.finishedAt)}
                </TableCell>
                <TableCell>
                  <div className="flex justify-end gap-1">
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={running || load.isPending}
                      onClick={() => load.mutate(crawl.databaseId)}
                    >
                      Load
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`Delete crawl ${crawl.databaseId}`}
                      onClick={() => setDeleting(crawl)}
                    >
                      <HugeiconsIcon icon={Delete02Icon} strokeWidth={2} />
                    </Button>
                  </div>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}

      <AlertDialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete crawl {deleting?.databaseId}?</AlertDialogTitle>
            <AlertDialogDescription>
              {deleting?.name} ({formatNumber(deleting?.urls ?? 0)} URLs) is removed from the
              crawl database. This cannot be undone.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Keep it</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => deleting && remove.mutate(deleting.databaseId)}
            >
              Delete
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
