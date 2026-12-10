import { type ComponentType, lazy } from "react";
import { About } from "../apps/about/About";
import { Files } from "../apps/files/Files";
import { Monitor } from "../apps/monitor/Monitor";
import { Settings } from "../apps/settings/Settings";
import { Store } from "../apps/store/Store";
import type { MessageKey } from "../i18n";
import type { MinSize } from "./geometry";
import { AboutIcon, FilesIcon, MonitorIcon, SettingsIcon, StoreIcon, TerminalIcon } from "./icons";

// xterm.js is large: load it only when the Terminal opens.
const Terminal = lazy(() => import("../apps/terminal/Terminal").then((m) => ({ default: m.Terminal })));

export type MenuItemSpec =
  | { labelKey: MessageKey; command: string; shortcut?: string }
  | { separator: true };
export type MenuSpec = { titleKey: MessageKey; items: MenuItemSpec[] };

export type AppDef = {
  id: string;
  titleKey: MessageKey;
  Icon: ComponentType;
  Component: ComponentType;
  /** Size of a new window, and the smallest it can be resized to. */
  size: { w: number; h: number };
  min: MinSize;
  resizable: boolean;
  /** Menus after the app-name menu, before Window and Help. */
  menus: MenuSpec[];
  /** Shown on the handheld home screen and in the launcher lists. */
  launcher: boolean;
};

const sep = { separator: true } as const;

export const APPS: AppDef[] = [
  {
    id: "files",
    titleKey: "apps.files",
    Icon: FilesIcon,
    Component: Files,
    size: { w: 920, h: 560 },
    min: { w: 520, h: 300 },
    resizable: true,
    launcher: true,
    menus: [
      {
        titleKey: "menu.file",
        items: [
          { labelKey: "files.newFolder", command: "newFolder" },
          { labelKey: "files.upload", command: "upload" },
          sep,
          { labelKey: "files.open", command: "open" },
          { labelKey: "files.download", command: "download" },
          { labelKey: "files.rename", command: "rename" },
          sep,
          { labelKey: "files.moveToTrash", command: "trash" },
        ],
      },
      { titleKey: "menu.edit", items: [{ labelKey: "menu.selectAll", command: "selectAll" }] },
      {
        titleKey: "menu.view",
        items: [
          { labelKey: "files.view.icons", command: "view.icons" },
          { labelKey: "files.view.list", command: "view.list" },
          sep,
          { labelKey: "files.sort.name", command: "sort.name" },
          { labelKey: "files.sort.modified", command: "sort.modified" },
          { labelKey: "files.sort.size", command: "sort.size" },
          { labelKey: "files.sort.kind", command: "sort.kind" },
        ],
      },
      {
        titleKey: "menu.go",
        items: [
          { labelKey: "files.back", command: "back" },
          { labelKey: "files.forward", command: "forward" },
          { labelKey: "files.enclosing", command: "up" },
          sep,
          { labelKey: "files.place.home", command: "go.home" },
          { labelKey: "files.place.documents", command: "go.documents" },
          { labelKey: "files.place.downloads", command: "go.downloads" },
          { labelKey: "files.place.media", command: "go.media" },
          { labelKey: "files.place.trash", command: "go.trash" },
        ],
      },
    ],
  },
  {
    id: "terminal",
    titleKey: "apps.terminal",
    Icon: TerminalIcon,
    Component: Terminal,
    size: { w: 720, h: 460 },
    min: { w: 400, h: 240 },
    resizable: true,
    launcher: true,
    menus: [
      {
        titleKey: "menu.shell",
        items: [
          { labelKey: "terminal.newTab", command: "newTab" },
          { labelKey: "terminal.closeTab", command: "closeTab" },
        ],
      },
      { titleKey: "menu.edit", items: [{ labelKey: "terminal.clear", command: "clear" }] },
    ],
  },
  {
    id: "monitor",
    titleKey: "apps.monitor",
    Icon: MonitorIcon,
    Component: Monitor,
    size: { w: 900, h: 620 },
    min: { w: 440, h: 320 },
    resizable: true,
    launcher: true,
    menus: [
      {
        titleKey: "menu.view",
        items: [
          { labelKey: "monitor.sortCpu", command: "sort.cpu" },
          { labelKey: "monitor.sortMemory", command: "sort.memory" },
        ],
      },
    ],
  },
  {
    id: "settings",
    titleKey: "apps.settings",
    Icon: SettingsIcon,
    Component: Settings,
    size: { w: 760, h: 560 },
    min: { w: 600, h: 400 },
    resizable: true,
    launcher: true,
    menus: [],
  },
  {
    id: "store",
    titleKey: "apps.store",
    Icon: StoreIcon,
    Component: Store,
    size: { w: 860, h: 580 },
    min: { w: 520, h: 360 },
    resizable: true,
    launcher: true,
    menus: [],
  },
  {
    id: "about",
    titleKey: "apps.about",
    Icon: AboutIcon,
    Component: About,
    size: { w: 300, h: 420 },
    min: { w: 300, h: 420 },
    resizable: false,
    launcher: true,
    menus: [],
  },
];

export function findApp(id: string): AppDef | undefined {
  return APPS.find((app) => app.id === id);
}

/** An app's icon at any size (the SVG fills the box). */
export function AppIcon({ app, className = "" }: { app: AppDef; className?: string }) {
  const { Icon } = app;
  return (
    <span className={`app-icon ${className}`} aria-hidden="true">
      <Icon />
    </span>
  );
}
