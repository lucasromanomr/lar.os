import { Monitor } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const vms: AppManifest = {
  id: "vms",
  titleKey: "apps.vms",
  adminOnly: true,
  icon: Monitor,
  tone: "purple",
  window: { width: 760, height: 560, minWidth: 380, minHeight: 360 },
  Component: lazy(() => import("./VirtualMachines").then((m) => ({ default: m.VirtualMachines }))),
};
