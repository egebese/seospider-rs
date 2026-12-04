import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react"
import {
  Alert02Icon,
  DashboardSquare01Icon,
  Database01Icon,
  Download04Icon,
  GridTableIcon,
} from "@hugeicons/core-free-icons"

import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarRail,
} from "@/components/ui/sidebar"
import type { SpecSummary } from "@/lib/api"
import { formatCompact } from "@/lib/format"
import type { View } from "@/lib/route"

export const VIEWS: { view: View; label: string; icon: IconSvgElement; group: string }[] = [
  { view: "overview", label: "Overview", icon: DashboardSquare01Icon, group: "Crawl" },
  { view: "urls", label: "URLs", icon: GridTableIcon, group: "Crawl" },
  { view: "issues", label: "Issues", icon: Alert02Icon, group: "Crawl" },
  { view: "exports", label: "Exports", icon: Download04Icon, group: "Crawl" },
  { view: "crawls", label: "Saved crawls", icon: Database01Icon, group: "Library" },
]

/** The mark: a web, in the green the original is known for. */
function Logo() {
  return (
    <div className="flex aspect-square size-7 items-center justify-center rounded-md bg-success text-background">
      <svg viewBox="0 0 24 24" className="size-4" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" aria-hidden>
        <path d="M12 4v16M4 12h16M6.3 6.3l11.4 11.4M17.7 6.3 6.3 17.7" />
      </svg>
    </div>
  )
}

export function AppSidebar({
  view,
  onNavigate,
  counts,
  spec,
}: {
  view: View
  onNavigate: (view: View) => void
  /** Badges beside the views that have a number worth showing. */
  counts: Partial<Record<View, number>>
  spec: SpecSummary | undefined
}) {
  const groups = [...new Set(VIEWS.map((item) => item.group))]
  return (
    <Sidebar collapsible="icon">
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size="lg" onClick={() => onNavigate("overview")}>
              <Logo />
              <div className="flex flex-col leading-tight">
                <span className="font-semibold">SEO Spider</span>
                <span className="text-muted-foreground">
                  {spec ? `Rust port · ${spec.version}` : "Rust port"}
                </span>
              </div>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        {groups.map((group) => (
          <SidebarGroup key={group}>
            <SidebarGroupLabel>{group}</SidebarGroupLabel>
            <SidebarGroupContent>
              <SidebarMenu>
                {VIEWS.filter((item) => item.group === group).map((item) => (
                  <SidebarMenuItem key={item.view}>
                    <SidebarMenuButton
                      tooltip={item.label}
                      isActive={view === item.view}
                      onClick={() => onNavigate(item.view)}
                    >
                      <HugeiconsIcon icon={item.icon} strokeWidth={2} />
                      <span>{item.label}</span>
                    </SidebarMenuButton>
                    {counts[item.view] !== undefined && (
                      <SidebarMenuBadge className="tabular-nums">
                        {formatCompact(counts[item.view] ?? 0)}
                      </SidebarMenuBadge>
                    )}
                  </SidebarMenuItem>
                ))}
              </SidebarMenu>
            </SidebarGroupContent>
          </SidebarGroup>
        ))}
      </SidebarContent>
      {spec && (
        <SidebarFooter className="group-data-[collapsible=icon]:hidden">
          <p className="px-2 pb-1 text-muted-foreground">
            {spec.issues} issue filters · {spec.tabs} tabs · {spec.reports} reports
          </p>
        </SidebarFooter>
      )}
      <SidebarRail />
    </Sidebar>
  )
}
