import * as React from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { GridTableIcon, Settings02Icon } from "@hugeicons/core-free-icons"

import { VIEWS } from "@/components/app-sidebar"
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
  CommandShortcut,
} from "@/components/ui/command"
import type { TabView } from "@/lib/api"
import { formatNumber } from "@/lib/format"
import type { Route } from "@/lib/route"

/** ⌘K: jump to a view, or straight to one of the Spider's tabs. */
export function CommandMenu({
  open,
  onOpenChange,
  tabs,
  onNavigate,
  onOpenSettings,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  tabs: TabView[]
  onNavigate: (next: Partial<Route>) => void
  onOpenSettings: () => void
}) {
  React.useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() === "k" && (event.metaKey || event.ctrlKey)) {
        event.preventDefault()
        onOpenChange(!open)
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [open, onOpenChange])

  const run = (action: () => void) => {
    onOpenChange(false)
    action()
  }

  return (
    <CommandDialog
      open={open}
      onOpenChange={onOpenChange}
      title="Jump to"
      description="Search the views and the Spider's tabs"
    >
      <Command>
        <CommandInput placeholder="Jump to a view or a tab" />
        <CommandList>
          <CommandEmpty>Nothing matches.</CommandEmpty>
          <CommandGroup heading="Views">
            {VIEWS.map((item) => (
              <CommandItem
                key={item.view}
                value={`view ${item.label}`}
                onSelect={() => run(() => onNavigate({ view: item.view }))}
              >
                <HugeiconsIcon icon={item.icon} strokeWidth={2} />
                {item.label}
              </CommandItem>
            ))}
            <CommandItem value="crawl settings configuration" onSelect={() => run(onOpenSettings)}>
              <HugeiconsIcon icon={Settings02Icon} strokeWidth={2} />
              Crawl settings
            </CommandItem>
          </CommandGroup>
          {tabs.length > 0 && (
            <>
              <CommandSeparator />
              <CommandGroup heading="Tabs">
                {tabs.map((tab) => (
                  <CommandItem
                    key={tab.key}
                    value={`tab ${tab.label}`}
                    onSelect={() =>
                      run(() =>
                        onNavigate({ view: "urls", tab: tab.key, filter: "all", url: null })
                      )
                    }
                  >
                    <HugeiconsIcon icon={GridTableIcon} strokeWidth={2} />
                    {tab.label}
                    <CommandShortcut>
                      {formatNumber(tab.filters[0]?.count ?? 0)}
                    </CommandShortcut>
                  </CommandItem>
                ))}
              </CommandGroup>
            </>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  )
}
