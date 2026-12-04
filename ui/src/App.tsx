import * as React from "react"
import { useQuery } from "@tanstack/react-query"
import { toast } from "sonner"

import { AppSidebar } from "@/components/app-sidebar"
import { CommandMenu } from "@/components/command-menu"
import { CrawlBar } from "@/components/crawl-bar"
import { CrawlSettingsSheet } from "@/components/crawl-settings"
import { LiveView, ProgressStrip } from "@/components/live"
import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { Skeleton } from "@/components/ui/skeleton"
import { CrawlsView } from "@/components/views/crawls-view"
import { ExportsView } from "@/components/views/exports-view"
import { IssuesView } from "@/components/views/issues-view"
import { OverviewView } from "@/components/views/overview-view"
import { StartView } from "@/components/views/start-view"
import { UrlsView } from "@/components/views/urls-view"
import {
  useCrawlState,
  useOverview,
  useProgress,
  useThroughput,
} from "@/hooks/use-crawl"
import { useCrawlControls } from "@/hooks/use-crawl-controls"
import { api } from "@/lib/api"
import { useRoute } from "@/lib/route"
import { useCrawlSettings } from "@/lib/settings"

export function App() {
  const [route, navigate] = useRoute()
  const progress = useProgress().data
  const version = progress?.version ?? 0
  const hasCrawl = progress?.has_crawl ?? false
  const running = progress?.running ?? false

  const state = useCrawlState(progress?.version).data
  const overview = useOverview(version, hasCrawl).data
  const spec = useQuery({ queryKey: ["spec"], queryFn: api.spec }).data
  const config = useQuery({ queryKey: ["config"], queryFn: api.config }).data
  const settings = useCrawlSettings(config?.defaults)
  const controls = useCrawlControls(settings.patch, "")
  const throughput = useThroughput(progress)

  const [settingsOpen, setSettingsOpen] = React.useState(false)
  const [commandOpen, setCommandOpen] = React.useState(false)

  // The bar opens on the URL of the crawl already on screen, once.
  const [prefilled, setPrefilled] = React.useState(false)
  if (!prefilled && progress) {
    setPrefilled(true)
    if (/^https?:\/\//.test(progress.start_url)) controls.setUrl(progress.start_url)
  }

  // A crawl that ends while another view is open still says so.
  const wasRunning = React.useRef(false)
  React.useEffect(() => {
    if (wasRunning.current && !running && progress) toast.success(progress.status)
    wasRunning.current = running
  }, [running, progress])

  const idle = !hasCrawl && !running
  let content: React.ReactNode
  if (!progress) {
    content = (
      <div className="p-6">
        <Skeleton className="h-40" />
      </div>
    )
  } else if (route.view === "crawls") {
    content = (
      <CrawlsView
        hasCrawl={hasCrawl}
        running={running}
        onLoaded={() => navigate({ view: "overview" })}
      />
    )
  } else if (idle) {
    content = (
      <StartView
        controls={controls}
        spec={spec}
        onShowCrawls={() => navigate({ view: "crawls" })}
      />
    )
  } else if (!hasCrawl || (running && route.view === "overview")) {
    content = <LiveView progress={progress} throughput={throughput} />
  } else if (route.view === "urls") {
    content = state ? (
      <UrlsView version={version} tabs={state.tabs} route={route} onNavigate={navigate} />
    ) : (
      <div className="p-6">
        <Skeleton className="h-40" />
      </div>
    )
  } else if (route.view === "issues") {
    content = <IssuesView overview={overview} onNavigate={navigate} />
  } else if (route.view === "exports") {
    content = <ExportsView version={version} />
  } else {
    content = <OverviewView overview={overview} onNavigate={navigate} />
  }

  return (
    <SidebarProvider className="h-svh">
      <AppSidebar
        view={route.view}
        onNavigate={(view) => navigate({ view })}
        counts={
          hasCrawl
            ? { urls: state?.urls, issues: overview?.issues.length }
            : {}
        }
        spec={spec}
      />
      <SidebarInset className="min-w-0 overflow-hidden">
        <CrawlBar
          controls={controls}
          progress={progress}
          showTarget={!idle || route.view === "crawls"}
          changedSettings={Object.keys(settings.patch).length}
          onOpenSettings={() => setSettingsOpen(true)}
          onOpenCommand={() => setCommandOpen(true)}
        />
        {progress?.running && <ProgressStrip progress={progress} throughput={throughput} />}
        <div className="min-h-0 flex-1 overflow-auto">{content}</div>
      </SidebarInset>
      <CrawlSettingsSheet
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        settings={settings}
      />
      <CommandMenu
        open={commandOpen}
        onOpenChange={setCommandOpen}
        tabs={state?.tabs ?? []}
        onNavigate={navigate}
        onOpenSettings={() => setSettingsOpen(true)}
      />
    </SidebarProvider>
  )
}

export default App
