import { Folder } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const files: AppManifest = {
  id: "files",
  titleKey: "apps.files",
  adminOnly: true,
  icon: Folder,
  tone: "blue",
  pinned: true,
  window: { width: 1040, height: 660, minWidth: 380, minHeight: 360 },
  Component: lazy(() => import("./Files").then((m) => ({ default: m.Files }))),
};
