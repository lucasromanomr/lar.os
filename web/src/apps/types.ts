import type { IconComponent } from "@/design/icons";
import type { ComponentType } from "react";
import type { Tone } from "@/design";
import type { MessageKey } from "@/i18n";

/**
 * Everything the shell needs to know about an app: how to show it in the Dock, the launcher
 * and the iPhone home screen, and how big its window starts. One `manifest.ts` per app folder,
 * listed in `registry.ts`.
 */
export type AppManifest = {
  id: string;
  titleKey: MessageKey;
  /** A name that is not translated (an installed app's own name); wins over `titleKey`. */
  title?: string;
  icon: IconComponent;
  /** A picture (an installed app's logo) shown instead of `icon` where the app is pictured. */
  iconSrc?: string | null;
  tone: Tone;
  /** Only administrators see and open it (the server refuses members anyway). */
  adminOnly?: boolean;
  /** Kept in the Dock even when closed. */
  pinned?: boolean;
  /** Starting and minimum window size on the desktop, in px. */
  window: { width: number; height: number; minWidth?: number; minHeight?: number };
  /** Optional control in the title bar on desktop and handheld screens. */
  TitleAction?: ComponentType;
  /** The app's root. Use `lazy()` so each app is its own chunk. */
  Component: ComponentType;
};
