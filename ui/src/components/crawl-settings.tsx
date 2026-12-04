import * as React from "react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { SETTING_GROUPS, type CrawlSettings, type Setting } from "@/lib/settings"

function SettingField({ setting, settings }: { setting: Setting; settings: CrawlSettings }) {
  const id = `setting-${setting.key}`
  const value = settings.value(setting.key)

  if (setting.kind === "switch") {
    return (
      <Field orientation="horizontal">
        <FieldContent>
          <FieldLabel htmlFor={id}>{setting.label}</FieldLabel>
          <FieldDescription>{setting.description}</FieldDescription>
        </FieldContent>
        <Switch
          id={id}
          checked={value === true}
          onCheckedChange={(checked) => settings.set(setting.key, checked)}
        />
      </Field>
    )
  }

  if (setting.kind === "choice") {
    return (
      <Field>
        <FieldLabel>{setting.label}</FieldLabel>
        <ToggleGroup
          type="single"
          variant="outline"
          spacing={0}
          value={typeof value === "string" ? value : ""}
          onValueChange={(next) => next && settings.set(setting.key, next)}
        >
          {setting.options.map((option) => (
            <ToggleGroupItem key={option.value} value={option.value}>
              {option.label}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <FieldDescription>{setting.description}</FieldDescription>
      </Field>
    )
  }

  if (setting.kind === "number") {
    if (setting.when && settings.value(setting.when) !== true) return null
    return (
      <Field>
        <FieldLabel htmlFor={id}>{setting.label}</FieldLabel>
        <Input
          id={id}
          type="number"
          inputMode="decimal"
          min={setting.min}
          max={setting.max}
          step={setting.step ?? 1}
          value={typeof value === "number" ? value : ""}
          onChange={(event) => {
            const next = event.target.valueAsNumber
            if (Number.isNaN(next)) return
            settings.set(setting.key, Math.min(setting.max, Math.max(setting.min, next)))
          }}
        />
        {setting.description && <FieldDescription>{setting.description}</FieldDescription>}
      </Field>
    )
  }

  return (
    <Field>
      <FieldLabel htmlFor={id}>{setting.label}</FieldLabel>
      <Input
        id={id}
        value={typeof value === "string" ? value : ""}
        onChange={(event) => settings.set(setting.key, event.target.value)}
      />
      <FieldDescription>{setting.description}</FieldDescription>
    </Field>
  )
}

export function CrawlSettingsSheet({
  open,
  onOpenChange,
  settings,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  settings: CrawlSettings
}) {
  const changes = Object.keys(settings.patch).length
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="gap-0 sm:max-w-md">
        <SheetHeader>
          <SheetTitle>Crawl settings</SheetTitle>
          <SheetDescription>
            Applied to the next crawl. Anything not listed here keeps the Spider&apos;s default.
          </SheetDescription>
        </SheetHeader>
        <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-6">
          <FieldGroup>
            {SETTING_GROUPS.map((group, index) => (
              <React.Fragment key={group.title}>
                {index > 0 && <FieldSeparator />}
                <FieldSet>
                  <FieldLegend>{group.title}</FieldLegend>
                  <FieldDescription>{group.description}</FieldDescription>
                  <FieldGroup>
                    {group.settings.map((setting) => (
                      <SettingField key={setting.key} setting={setting} settings={settings} />
                    ))}
                  </FieldGroup>
                </FieldSet>
              </React.Fragment>
            ))}
          </FieldGroup>
        </div>
        <SheetFooter className="flex-row items-center justify-between border-t py-3">
          <Badge variant={changes > 0 ? "info" : "secondary"}>
            {changes === 0 ? "Defaults" : `${changes} changed`}
          </Badge>
          <Button variant="outline" disabled={changes === 0} onClick={settings.reset}>
            Reset to defaults
          </Button>
        </SheetFooter>
      </SheetContent>
    </Sheet>
  )
}
