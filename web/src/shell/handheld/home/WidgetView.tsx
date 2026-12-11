import { Boxes, Clock, CloudSun, Container, Cpu, Download, Globe, HardDrive, type IconComponent, LayoutGrid, Link2, Music, NotebookPen, Power, Wifi, Zap } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Tone } from "@/design";
import { t } from "@/i18n";
import { ClockWidget } from "../../desktop/widgets/ClockWidget";
import { NetworkWidget } from "../../desktop/widgets/NetworkWidget";
import { NoteWidget } from "../../desktop/widgets/NoteWidget";
import { StorageWidget } from "../../desktop/widgets/StorageWidget";
import { SystemWidget } from "../../desktop/widgets/SystemWidget";
import { UptimeWidget } from "../../desktop/widgets/UptimeWidget";
import { LinksWidget } from "../../desktop/widgets/LinksWidget";
import { PlayerWidget } from "../../desktop/widgets/PlayerWidget";
import { WeatherWidget } from "../../desktop/widgets/WeatherWidget";
import { WidgetLookContext } from "../../desktop/widgets/widgetLook";
import { DockerWidget } from "../../desktop/widgets/server/DockerWidget";
import { AppWidget } from "../../desktop/widgets/server/AppWidget";
import { AppsWidget } from "../../desktop/widgets/server/AppsWidget";
import { DisksWidget } from "../../desktop/widgets/server/DisksWidget";
import { PowerWidget } from "../../desktop/widgets/server/PowerWidget";
import { RemoteWidget } from "../../desktop/widgets/server/RemoteWidget";
import { UpdatesWidget } from "../../desktop/widgets/server/UpdatesWidget";
import type { HomeWidget, WidgetInfo, WidgetKind } from "./widgetModel";

/** Icon and colour of each widget kind, for the add list and as the default look. */
export const WIDGET_LOOK: Record<WidgetKind, { icon: IconComponent; tone: Tone }> = {
  storage: { icon: HardDrive, tone: "orange" },
  system: { icon: Cpu, tone: "indigo" },
  network: { icon: Wifi, tone: "blue" },
  uptime: { icon: Power, tone: "green" },
  clock: { icon: Clock, tone: "graphite" },
  note: { icon: NotebookPen, tone: "yellow" },
  app: { icon: Boxes, tone: "indigo" },
  apps: { icon: LayoutGrid, tone: "purple" },
  disks: { icon: HardDrive, tone: "teal" },
  updates: { icon: Download, tone: "blue" },
  remote: { icon: Globe, tone: "blue" },
  power: { icon: Zap, tone: "yellow" },
  links: { icon: Link2, tone: "pink" },
  player: { icon: Music, tone: "red" },
  docker: { icon: Container, tone: "blue" },
  weather: { icon: CloudSun, tone: "blue" },
};

const NAMES = {
  storage: "widgets.storage",
  system: "widgets.system",
  network: "monitor.network",
  uptime: "widgets.uptime",
  clock: "widgets.clock",
  note: "widgets.note",
  app: "widgets.app",
  apps: "widgets.apps",
  disks: "widgets.disks",
  updates: "widgets.updates",
  remote: "widgets.remote",
  power: "widgets.power",
  links: "widgets.links",
  player: "player.nowPlaying",
  docker: "widgets.docker",
  weather: "widgets.weather",
} as const satisfies Record<WidgetKind, string>;

const INFO_NAMES = {
  cpu: "monitor.cpu",
  memory: "home.info.memory",
  temperature: "home.info.temperature",
  download: "monitor.download",
  upload: "monitor.upload",
  chart: "home.info.chart",
  date: "home.info.date",
  seconds: "home.info.seconds",
  cities: "home.info.cities",
  network: "home.info.network",
  hourly: "home.info.hourly",
  daily: "home.info.daily",
  details: "home.info.details",
} as const satisfies Record<WidgetInfo, string>;

/** The widget's name in the interface language. */
export function widgetName(kind: WidgetKind): string {
  return t(NAMES[kind]);
}

/** A detail's name in the interface language. */
export function infoName(key: WidgetInfo): string {
  return t(INFO_NAMES[key]);
}

type Props = { widget: HomeWidget; metrics: SystemMetrics | null; summary: SystemSummaryDto | null };

function Content({ widget, metrics, summary }: Props) {
  const has = (key: WidgetInfo) => widget.info.includes(key);
  switch (widget.kind) {
    case "storage":
      return <StorageWidget metrics={metrics} />;
    case "system":
      return <SystemWidget metrics={metrics} show={(["cpu", "memory", "temperature"] as const).filter(has)} />;
    case "network":
      return <NetworkWidget metrics={metrics} show={(["download", "upload", "chart"] as const).filter((k) => has(k) && (k !== "chart" || widget.size !== "small"))} />;
    case "uptime":
      return <UptimeWidget summary={summary} />;
    case "clock":
      return <ClockWidget widget={widget} />;
    case "note":
      return <NoteWidget note={widget.note} />;
    case "app":
      return <AppWidget widget={widget} />;
    case "apps":
      return <AppsWidget size={widget.size} />;
    case "disks":
      return <DisksWidget size={widget.size} />;
    case "updates":
      return <UpdatesWidget />;
    case "remote":
      return <RemoteWidget size={widget.size} />;
    case "power":
      return <PowerWidget size={widget.size} />;
    case "links":
      return <LinksWidget widget={widget} />;
    case "player":
      return <PlayerWidget size={widget.size} />;
    case "docker":
      return <DockerWidget size={widget.size} />;
    case "weather":
      return <WeatherWidget widget={widget} />;
  }
}

/** One widget drawn with its look and the details it is set to show. A small network widget has no room for its chart. */
export function WidgetView(props: Props) {
  const { style = "glass", tone = null, size } = props.widget;
  return (
    <WidgetLookContext value={{ style, tone, size }}>
      <Content {...props} />
    </WidgetLookContext>
  );
}
