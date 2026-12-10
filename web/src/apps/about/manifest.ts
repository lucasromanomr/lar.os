import { Info } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const about: AppManifest = {
  id: "about",
  titleKey: "apps.about",
  icon: Info,
  tone: "graphite",
  window: { width: 420, height: 460, minWidth: 360, minHeight: 380 },
  Component: lazy(() => import("./About").then((m) => ({ default: m.About }))),
};
