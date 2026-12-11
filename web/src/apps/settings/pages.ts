// Settings pages, grouped in sidebar sections. Adding a page: a component in this folder (or
// in the feature's own folder) and one entry here.

import type { IconComponent } from "@/design/icons";
import { Container, Folder, FolderSync, Globe, HardDrive, Info, Palette, UserCircle, Wifi, Wrench, Zap } from "@/design/icons";
import { type ComponentType, lazy } from "react";
import type { Tone } from "@/design";
import type { MessageKey } from "@/i18n";

export type SettingsPage = {
  id: string;
  titleKey: MessageKey;
  icon: IconComponent;
  tone: Tone;
  /** Sidebar group the page sits in; `account` is the profile card above the groups. */
  section: "account" | "system" | "personal";
  Component: ComponentType;
};

export const PAGES: readonly SettingsPage[] = [
  { id: "account", titleKey: "settings.account", icon: UserCircle, tone: "blue", section: "account",
    Component: lazy(() => import("./account/AccountPage").then((m) => ({ default: m.AccountPage }))) },
  { id: "general", titleKey: "settings.general", icon: Info, tone: "graphite", section: "system",
    Component: lazy(() => import("./GeneralPage").then((m) => ({ default: m.GeneralPage }))) },
  { id: "network", titleKey: "settings.network", icon: Wifi, tone: "blue", section: "system",
    Component: lazy(() => import("./network/NetworkPage").then((m) => ({ default: m.NetworkPage }))) },
  { id: "remote", titleKey: "settings.remote", icon: Globe, tone: "blue", section: "system",
    Component: lazy(() => import("./remote/RemoteAccessPage").then((m) => ({ default: m.RemoteAccessPage }))) },
  { id: "sharing", titleKey: "settings.sharing", icon: FolderSync, tone: "cyan", section: "system",
    Component: lazy(() => import("./sharing/SharingPage").then((m) => ({ default: m.SharingPage }))) },
  { id: "storage", titleKey: "settings.storage", icon: HardDrive, tone: "graphite", section: "system",
    Component: lazy(() => import("./storage/StoragePage").then((m) => ({ default: m.StoragePage }))) },
  { id: "docker", titleKey: "settings.docker", icon: Container, tone: "blue", section: "system", Component: lazy(() => import("./docker/DockerPage").then((m) => ({ default: m.DockerPage }))) },
  { id: "energy", titleKey: "settings.energy", icon: Zap, tone: "green", section: "system",
    Component: lazy(() => import("./energy/EnergyPage").then((m) => ({ default: m.EnergyPage }))) },
  { id: "advanced", titleKey: "settings.advanced", icon: Wrench, tone: "graphite", section: "system",
    Component: lazy(() => import("./advanced/AdvancedPage").then((m) => ({ default: m.AdvancedPage }))) },
  { id: "files", titleKey: "settings.files", icon: Folder, tone: "blue", section: "personal",
    Component: lazy(() => import("@/apps/files/settings/FilesSettingsPage").then((m) => ({ default: m.FilesSettingsPage }))) },
  { id: "appearance", titleKey: "settings.appearance", icon: Palette, tone: "purple", section: "personal",
    Component: lazy(() => import("./AppearancePage").then((m) => ({ default: m.AppearancePage }))) },
];

export const SECTIONS = [
  { id: "system", titleKey: "settings.section.system" },
  { id: "personal", titleKey: "settings.section.personal" },
] as const satisfies ReadonlyArray<{ id: SettingsPage["section"]; titleKey: MessageKey }>;
