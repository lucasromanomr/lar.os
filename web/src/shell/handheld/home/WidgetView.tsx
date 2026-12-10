import { Cpu, HardDrive, type IconComponent, Power, Wifi } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Tone } from "@/design";
import { t } from "@/i18n";
import { NetworkWidget } from "../../desktop/widgets/NetworkWidget";
import { StorageWidget } from "../../desktop/widgets/StorageWidget";
import { SystemWidget } from "../../desktop/widgets/SystemWidget";
import { UptimeWidget } from "../../desktop/widgets/UptimeWidget";
import type { HomeWidget, WidgetInfo, WidgetKind } from "./homeLayout";

/** Icon and colour of each widget kind, for the add list. */
export const WIDGET_LOOK: Record<WidgetKind, { icon: IconComponent; tone: Tone }> = {
  storage: { icon: HardDrive, tone: "orange" },
  system: { icon: Cpu, tone: "indigo" },
  network: { icon: Wifi, tone: "blue" },
  uptime: { icon: Power, tone: "green" },
};

/** The widget's name in the interface language. */
export function widgetName(kind: WidgetKind): string {
  return t(({ storage: "widgets.storage", system: "widgets.system", network: "monitor.network", uptime: "widgets.uptime" } as const)[kind]);
}

/** A detail's name in the interface language. */
export function infoName(key: WidgetInfo): string {
  return t(({ cpu: "monitor.cpu", memory: "home.info.memory", temperature: "home.info.temperature", download: "monitor.download", upload: "monitor.upload", chart: "home.info.chart" } as const)[key]);
}

type Props = { widget: HomeWidget; metrics: SystemMetrics | null; summary: SystemSummaryDto | null };

/** One home screen widget drawn with the details it is set to show. A small network widget has no room for its chart. */
export function WidgetView({ widget, metrics, summary }: Props) {
  const has = (key: WidgetInfo) => widget.info.includes(key);
  switch (widget.kind) {
    case "storage":
      return <StorageWidget metrics={metrics} />;
    case "system":
      return <SystemWidget metrics={metrics} show={(["cpu", "memory", "temperature"] as const).filter(has)} />;
    case "network":
      return <NetworkWidget metrics={metrics} show={(["download", "upload", "chart"] as const).filter((k) => has(k) && (k !== "chart" || widget.size === "wide"))} />;
    case "uptime":
      return <UptimeWidget summary={summary} />;
  }
}
