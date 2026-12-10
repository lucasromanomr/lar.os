import { Activity, Info, type LucideIcon } from "lucide-react";
import type { ComponentType } from "react";
import { About } from "../apps/about/About";
import { Monitor } from "../apps/monitor/Monitor";
import type { MessageKey } from "../i18n";

export type AppDef = {
  id: string;
  titleKey: MessageKey;
  icon: LucideIcon;
  /** CSS class with the icon tile's colours. */
  tone: string;
  /** Also kept in the handheld dock, under the home grid. */
  pinned: boolean;
  Component: ComponentType;
};

export const APPS: AppDef[] = [
  { id: "monitor", titleKey: "apps.monitor", icon: Activity, tone: "tone-coral", pinned: true, Component: Monitor },
  { id: "about", titleKey: "apps.about", icon: Info, tone: "tone-slate", pinned: false, Component: About },
];

export function findApp(id: string): AppDef | undefined {
  return APPS.find((app) => app.id === id);
}

export function AppIcon({ app, size = "md" }: { app: AppDef; size?: "md" | "lg" }) {
  const Icon = app.icon;
  return (
    <span className={`app-icon app-icon-${size} ${app.tone}`} aria-hidden="true">
      <Icon strokeWidth={2.2} />
    </span>
  );
}
