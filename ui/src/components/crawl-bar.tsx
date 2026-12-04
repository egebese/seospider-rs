import { HugeiconsIcon } from "@hugeicons/react"
import {
  Globe02Icon,
  ListViewIcon,
  Moon02Icon,
  PlayIcon,
  Search01Icon,
  Settings02Icon,
  StopIcon,
  Sun03Icon,
} from "@hugeicons/core-free-icons"

import { useTheme } from "@/components/theme-provider"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@/components/ui/input-group"
import { Kbd } from "@/components/ui/kbd"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { SidebarTrigger } from "@/components/ui/sidebar"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import type { CrawlControls, CrawlMode } from "@/hooks/use-crawl-controls"
import type { Progress } from "@/lib/api"
import { formatNumber } from "@/lib/format"

/** The target of the crawl: one start URL, or a pasted list. */
export function CrawlTarget({
  controls,
  disabled,
  autoFocus,
}: {
  controls: CrawlControls
  disabled: boolean
  autoFocus?: boolean
}) {
  if (controls.mode === "list") {
    const count = controls.listUrls.length
    return (
      <Popover>
        <PopoverTrigger asChild>
          <Button variant="outline" className="min-w-0 flex-1 justify-start" disabled={disabled}>
            <HugeiconsIcon icon={ListViewIcon} strokeWidth={2} data-icon="inline-start" />
            <span className="truncate">
              {count === 0 ? "Paste the URLs to crawl" : `${formatNumber(count)} URLs`}
            </span>
          </Button>
        </PopoverTrigger>
        <PopoverContent align="start" className="flex w-(--radix-popover-trigger-width) min-w-80 flex-col gap-2">
          <Textarea
            aria-label="URLs to crawl, one per line"
            autoFocus
            rows={10}
            className="font-mono"
            placeholder={"https://example.com/\nhttps://example.com/pricing"}
            value={controls.list}
            onChange={(event) => controls.setList(event.target.value)}
          />
          <p className="text-muted-foreground">
            One URL per line. Only these URLs are requested; their links are not followed.
          </p>
        </PopoverContent>
      </Popover>
    )
  }
  return (
    <InputGroup className="min-w-0 flex-1">
      <InputGroupAddon>
        <HugeiconsIcon icon={Globe02Icon} strokeWidth={2} />
      </InputGroupAddon>
      <InputGroupInput
        aria-label="URL to crawl"
        type="url"
        inputMode="url"
        autoComplete="off"
        spellCheck={false}
        autoFocus={autoFocus}
        placeholder="https://example.com/"
        className="font-mono"
        disabled={disabled}
        value={controls.url}
        onChange={(event) => controls.setUrl(event.target.value)}
        onKeyDown={(event) => event.key === "Enter" && controls.start()}
      />
    </InputGroup>
  )
}

export function CrawlModeToggle({
  controls,
  disabled,
}: {
  controls: CrawlControls
  disabled: boolean
}) {
  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      disabled={disabled}
      value={controls.mode}
      onValueChange={(mode) => mode && controls.setMode(mode as CrawlMode)}
    >
      <ToggleGroupItem value="spider">Spider</ToggleGroupItem>
      <ToggleGroupItem value="list">List</ToggleGroupItem>
    </ToggleGroup>
  )
}

export function StartStopButton({
  controls,
  progress,
}: {
  controls: CrawlControls
  progress: Progress | undefined
}) {
  if (progress?.running) {
    return (
      <Button variant="destructive" disabled={progress.stopping} onClick={controls.stop}>
        {progress.stopping ? (
          <Spinner data-icon="inline-start" />
        ) : (
          <HugeiconsIcon icon={StopIcon} strokeWidth={2} data-icon="inline-start" />
        )}
        {progress.stopping ? "Stopping" : "Stop"}
      </Button>
    )
  }
  return (
    <Button disabled={!controls.canStart || controls.starting} onClick={controls.start}>
      {controls.starting ? (
        <Spinner data-icon="inline-start" />
      ) : (
        <HugeiconsIcon icon={PlayIcon} strokeWidth={2} data-icon="inline-start" />
      )}
      Start
    </Button>
  )
}

export function CrawlBar({
  controls,
  progress,
  showTarget,
  changedSettings,
  onOpenSettings,
  onOpenCommand,
}: {
  controls: CrawlControls
  progress: Progress | undefined
  /** Off on the start screen, which has the same controls at its centre. */
  showTarget: boolean
  changedSettings: number
  onOpenSettings: () => void
  onOpenCommand: () => void
}) {
  const { theme, setTheme } = useTheme()
  const running = progress?.running ?? false
  const dark =
    theme === "dark" ||
    (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches)

  return (
    <header className="flex h-12 shrink-0 items-center gap-2 border-b px-3">
      <SidebarTrigger />
      {showTarget && (
        <>
          <CrawlModeToggle controls={controls} disabled={running} />
          <div className="flex max-w-2xl min-w-0 flex-1 items-center gap-2">
            <CrawlTarget controls={controls} disabled={running} />
            <StartStopButton controls={controls} progress={progress} />
          </div>
        </>
      )}
      <Tooltip>
        <TooltipTrigger asChild>
          <Button variant="outline" onClick={onOpenSettings}>
            <HugeiconsIcon icon={Settings02Icon} strokeWidth={2} data-icon="inline-start" />
            Settings
            {changedSettings > 0 && <Badge variant="info">{changedSettings}</Badge>}
          </Button>
        </TooltipTrigger>
        <TooltipContent>Crawl configuration</TooltipContent>
      </Tooltip>
      <div className="ml-auto flex items-center gap-1">
        <Button variant="outline" className="text-muted-foreground" onClick={onOpenCommand}>
          <HugeiconsIcon icon={Search01Icon} strokeWidth={2} data-icon="inline-start" />
          <span className="hidden lg:inline">Jump to</span>
          <Kbd>⌘K</Kbd>
        </Button>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Toggle theme"
              onClick={() => setTheme(dark ? "light" : "dark")}
            >
              <HugeiconsIcon icon={dark ? Sun03Icon : Moon02Icon} strokeWidth={2} />
            </Button>
          </TooltipTrigger>
          <TooltipContent>{dark ? "Light theme" : "Dark theme"}</TooltipContent>
        </Tooltip>
      </div>
    </header>
  )
}
