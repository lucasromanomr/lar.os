import { Boxes } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const installed: AppManifest = {
  id: "installed",
  titleKey: "apps.installed",
  adminOnly: true,
  icon: Boxes,
  tone: "indigo",
  pinned: true,
  window: { width: 960, height: 640, minWidth: 420, minHeight: 420 },
  Component: lazy(() => import("./Installed").then((m) => ({ default: m.Installed }))),
};
