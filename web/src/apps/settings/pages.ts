// Settings pages, grouped in sidebar sections. Adding a page: a component in this folder (or
// in the feature's own folder) and one entry here.

import type { IconComponent } from "@/design/icons";
import { Archive, BellRing, Bot, History, Container, Download, Folder, FolderSync, Globe, HardDrive, Info, NotebookPen, Palette, UserCircle, Users, Wifi, Wrench, Zap } from "@/design/icons";
import { type ComponentType, lazy } from "react";
import type { Tone } from "@/design";
import { isAdmin } from "@/auth/currentUser";
import type { Destination } from "./settingSearch";
import type { MessageKey } from "@/i18n";

export type SettingsPage = {
  id: string;
  titleKey: MessageKey;
  icon: IconComponent;
  tone: Tone;
  /** Sidebar group the page sits in; `account` is the profile card above the groups. */
  section: "account" | "system" | "personal";
  /** Only administrators see it: these pages change the whole server. */
  adminOnly?: boolean;
  Component: ComponentType<{ target?: Destination | null }>;
};

export const PAGES: readonly SettingsPage[] = [
  { id: "account", titleKey: "settings.account", icon: UserCircle, tone: "blue", section: "account",
    Component: lazy(() => import("./account/AccountPage").then((m) => ({ default: m.AccountPage }))) },
  { id: "general", titleKey: "settings.general", icon: Info, tone: "graphite", section: "system", adminOnly: true,
    Component: lazy(() => import("./GeneralPage").then((m) => ({ default: m.GeneralPage }))) },
  { id: "updates", titleKey: "settings.general.update", icon: Download, tone: "blue", section: "system", adminOnly: true,
    Component: lazy(() => import("./general/SoftwareUpdatePage").then((m) => ({ default: m.SoftwareUpdatePage }))) },
  { id: "tutorials", titleKey: "tutorials.title", icon: NotebookPen, tone: "teal", section: "system",
    Component: lazy(() => import("./tutorials/TutorialsPage").then((m) => ({ default: m.TutorialsPage }))) },
  { id: "network", titleKey: "settings.network", icon: Wifi, tone: "blue", section: "system", adminOnly: true,
    Component: lazy(() => import("./network/NetworkPage").then((m) => ({ default: m.NetworkPage }))) },
  { id: "remote", titleKey: "settings.remote", icon: Globe, tone: "blue", section: "system", adminOnly: true,
    Component: lazy(() => import("./remote/RemoteAccessPage").then((m) => ({ default: m.RemoteAccessPage }))) },
  { id: "sharing", titleKey: "settings.sharing", icon: FolderSync, tone: "cyan", section: "system", adminOnly: true,
    Component: lazy(() => import("./sharing/SharingPage").then((m) => ({ default: m.SharingPage }))) },
  { id: "storage", titleKey: "settings.storage", icon: HardDrive, tone: "graphite", section: "system", adminOnly: true,
    Component: lazy(() => import("./storage/StoragePage").then((m) => ({ default: m.StoragePage }))) },
  { id: "backups", titleKey: "settings.backups", icon: Archive, tone: "green", section: "system", adminOnly: true,
    Component: lazy(() => import("./backups/BackupsPage").then((m) => ({ default: m.BackupsPage }))) },
  { id: "docker", titleKey: "settings.docker", icon: Container, tone: "blue", section: "system", adminOnly: true, Component: lazy(() => import("./docker/DockerPage").then((m) => ({ default: m.DockerPage }))) },
  { id: "energy", titleKey: "settings.energy", icon: Zap, tone: "green", section: "system", adminOnly: true,
    Component: lazy(() => import("./energy/EnergyPage").then((m) => ({ default: m.EnergyPage }))) },
  { id: "notifications", titleKey: "settings.notifications", icon: BellRing, tone: "red", section: "system", adminOnly: true,
    Component: lazy(() => import("./notifications/NotificationsPage").then((m) => ({ default: m.NotificationsPage }))) },
  { id: "activity", titleKey: "settings.activity", icon: History, tone: "graphite", section: "system", adminOnly: true,
    Component: lazy(() => import("./activity/ActivityPage").then((m) => ({ default: m.ActivityPage }))) },
  { id: "automations", titleKey: "settings.automations", icon: Zap, tone: "indigo", section: "system", adminOnly: true,
    Component: lazy(() => import("./automations/AutomationsPage").then((m) => ({ default: m.AutomationsPage }))) },
  { id: "users", titleKey: "settings.users", icon: Users, tone: "orange", section: "system", adminOnly: true,
    Component: lazy(() => import("./users/UsersPage").then((m) => ({ default: m.UsersPage }))) },
  { id: "advanced", titleKey: "settings.advanced", icon: Wrench, tone: "graphite", section: "system", adminOnly: true,
    Component: lazy(() => import("./advanced/AdvancedPage").then((m) => ({ default: m.AdvancedPage }))) },
  { id: "files", titleKey: "settings.files", icon: Folder, tone: "blue", section: "personal",
    Component: lazy(() => import("@/apps/files/settings/FilesSettingsPage").then((m) => ({ default: m.FilesSettingsPage }))) },
  { id: "api", titleKey: "settings.api", icon: Bot, tone: "purple", section: "personal",
    Component: lazy(() => import("./api/ApiPage").then((m) => ({ default: m.ApiPage }))) },
  { id: "appearance", titleKey: "settings.appearance", icon: Palette, tone: "purple", section: "personal", adminOnly: true,
    Component: lazy(() => import("./AppearancePage").then((m) => ({ default: m.AppearancePage }))) },
];

/** The pages the signed-in user may open, in sidebar order. */
export function visiblePages(): SettingsPage[] {
  return PAGES.filter((p) => !p.adminOnly || isAdmin());
}

export const SECTIONS = [
  { id: "system", titleKey: "settings.section.system" },
  { id: "personal", titleKey: "settings.section.personal" },
] as const satisfies ReadonlyArray<{ id: SettingsPage["section"]; titleKey: MessageKey }>;
