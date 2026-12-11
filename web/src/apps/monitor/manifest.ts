import { Activity } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const monitor: AppManifest = {
  id: "monitor",
  titleKey: "apps.monitor",
  adminOnly: true,
  icon: Activity,
  tone: "teal",
  pinned: true,
  window: { width: 980, height: 680, minWidth: 420, minHeight: 360 },
  Component: lazy(() => import("./Monitor").then((m) => ({ default: m.Monitor }))),
};
