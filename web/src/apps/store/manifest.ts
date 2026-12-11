import { ShoppingBag } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const store: AppManifest = {
  id: "store",
  titleKey: "apps.store",
  adminOnly: true,
  icon: ShoppingBag,
  tone: "blue",
  pinned: true,
  window: { width: 1040, height: 700, minWidth: 420, minHeight: 440 },
  Component: lazy(() => import("./Store").then((m) => ({ default: m.Store }))),
};
