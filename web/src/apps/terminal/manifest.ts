import { SquareTerminal } from "@/design/icons";
import { lazy } from "react";
import type { AppManifest } from "../types";

export const terminal: AppManifest = {
  id: "terminal",
  titleKey: "apps.terminal",
  adminOnly: true,
  icon: SquareTerminal,
  tone: "dark",
  pinned: true,
  window: { width: 820, height: 520, minWidth: 420, minHeight: 280 },
  Component: lazy(() => import("./TerminalApp").then((m) => ({ default: m.TerminalApp }))),
};
