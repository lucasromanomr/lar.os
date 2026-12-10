import { Code, Folder, KeyRound, Network, Pencil, SlidersHorizontal, Tag } from "@/design/icons";
import type { ReactNode } from "react";
import type { SettingsPage } from "./pages";

/** The glyph of each settings page, in the sheet's list and on the app's page. */
export const PAGE_ICONS: Record<SettingsPage, ReactNode> = {
  general: <Pencil aria-hidden="true" />,
  runtime: <SlidersHorizontal aria-hidden="true" />,
  ports: <Network aria-hidden="true" />,
  env: <KeyRound aria-hidden="true" />,
  volumes: <Folder aria-hidden="true" />,
  labels: <Tag aria-hidden="true" />,
  compose: <Code aria-hidden="true" />,
};
