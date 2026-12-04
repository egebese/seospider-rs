import { Badge } from "@/components/ui/badge"
import { cn } from "@/lib/utils"

type BadgeVariant = React.ComponentProps<typeof Badge>["variant"]

/** A response code, coloured by its class. `0` is a request that got no response. */
export function StatusBadge({ code }: { code: number | string }) {
  const value = Number(code)
  const variant: BadgeVariant =
    value >= 500
      ? "destructive"
      : value >= 400
        ? "warning"
        : value >= 300
          ? "info"
          : value >= 200
            ? "success"
            : "secondary"
  return (
    <Badge variant={variant} className="font-mono tabular-nums">
      {value > 0 ? value : "—"}
    </Badge>
  )
}

export function IndexabilityBadge({ value }: { value: string }) {
  return <Badge variant={value === "Indexable" ? "success" : "secondary"}>{value}</Badge>
}

const SEVERITY: Record<string, { label: string; variant: BadgeVariant }> = {
  ISSUE: { label: "Issue", variant: "destructive" },
  WARNING: { label: "Warning", variant: "warning" },
  OPPORTUNITY: { label: "Opportunity", variant: "info" },
}

/** The registry's issue type: an error, something to check, or something to improve. */
export function SeverityBadge({ severity }: { severity: string }) {
  const known = SEVERITY[severity.toUpperCase()]
  return (
    <Badge variant={known?.variant ?? "secondary"}>{known?.label ?? severity}</Badge>
  )
}

const PRIORITY: Record<string, { label: string; dot: string }> = {
  HIGH: { label: "High", dot: "bg-destructive" },
  MEDIUM: { label: "Medium", dot: "bg-warning" },
  LOW: { label: "Low", dot: "bg-muted-foreground" },
}

export function PriorityBadge({ priority }: { priority: string }) {
  const known = PRIORITY[priority.toUpperCase()]
  return (
    <Badge variant="outline">
      <span
        aria-hidden
        className={cn("size-1.5 rounded-full", known?.dot ?? "bg-muted-foreground")}
      />
      {known?.label ?? priority}
    </Badge>
  )
}
