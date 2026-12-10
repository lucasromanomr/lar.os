import { CircleMinus, ExternalLink, PanelBottom, X } from "@/design/icons";
import type { PointerEvent } from "react";
import type { AppManifest } from "@/apps/types";
import { AppIcon, ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import styles from "./Dock.module.css";

type Props = {
  app: AppManifest;
  running: boolean;
  active: boolean;
  onActivate: () => void;
  /** The menu's Show: brings the window up, never minimises it (unlike a click on the active app). */
  onShow: () => void;
  onClose: () => void;
  /** Whether the app stays in the Dock when closed, and the menu entry that switches it. */
  kept: { on: boolean; toggle: () => void };
  /** Being dragged to a new place. */
  lifted?: boolean;
  onPointerDown?: (event: PointerEvent<HTMLElement>) => void;
};

/**
 * One Dock icon: tooltip on hover, a bar under it while the app is open, and a menu on
 * right-click or long press (open or show, keep in or remove from the Dock, quit). A kept app
 * drags to a new place among the kept ones.
 */
export function DockItem({ app, running, active, onActivate, onShow, onClose, kept, lifted, onPointerDown }: Props) {
  const title = t(app.titleKey);
  const keepItem = { label: t(kept.on ? "home.removeFromDock" : "dock.keep"), icon: kept.on ? <CircleMinus /> : <PanelBottom />, onSelect: kept.toggle };
  const items = running
    ? [{ label: t("dock.show"), icon: <ExternalLink />, onSelect: onShow }, keepItem, { kind: "separator" as const }, { label: t("dock.quit"), icon: <X />, onSelect: onClose }]
    : [{ label: t("dock.open"), icon: <ExternalLink />, onSelect: onActivate }, keepItem];
  return (
    <li className={cx(styles.item, lifted && styles.lifted)} onPointerDown={onPointerDown}>
      <ContextMenuArea items={items}>
        <button
          type="button"
          className={cx(styles.button, active && styles.active)}
          aria-label={running ? t("dock.running", { app: title }) : title}
          onClick={onActivate}
        >
          <AppIcon icon={app.icon} tone={app.tone} size={48} />
          <span className={styles.tooltip} aria-hidden="true">
            {title}
          </span>
        </button>
      </ContextMenuArea>
      {running && <span className={styles.indicator} aria-hidden="true" />}
    </li>
  );
}
