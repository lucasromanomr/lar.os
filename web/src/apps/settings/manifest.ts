import { Settings } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const settings: AppManifest = {
  id: "settings",
  titleKey: "apps.settings",
  icon: Settings,
  tone: "graphite",
  pinned: true,
  window: { width: 920, height: 640, minWidth: 420, minHeight: 400 },
  Component: lazy(() => import("./Settings").then((m) => ({ default: m.Settings }))),
};
