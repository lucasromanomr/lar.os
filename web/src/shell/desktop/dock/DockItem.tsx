import { CircleMinus, ExternalLink, PanelBottom, X } from "@/design/icons";
import type { PointerEvent } from "react";
import { ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import styles from "./Dock.module.css";
import type { DockEntry } from "./useDockEntries";

type Props = {
  entry: DockEntry;
  running: boolean;
  active: boolean;
  minimized?: boolean;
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
export function DockItem({ entry, running, active, minimized, onActivate, onShow, onClose, kept, lifted, onPointerDown }: Props) {
  const { title } = entry;
  const keepItem = { label: t(kept.on ? "home.removeFromDock" : "dock.keep"), icon: kept.on ? <CircleMinus /> : <PanelBottom />, onSelect: kept.toggle };
  const items = running
    ? [{ label: t("dock.show"), icon: <ExternalLink />, onSelect: onShow }, keepItem, { kind: "separator" as const }, { label: t("dock.quit"), icon: <X />, onSelect: onClose }]
    : [{ label: t("dock.open"), icon: <ExternalLink />, onSelect: onActivate }, keepItem];
  return (
    <li className={cx(styles.item, lifted && styles.lifted)} onPointerDown={onPointerDown} data-dock-kept={kept.on || undefined}>
      <ContextMenuArea items={items} tooltip={{ content: title, side: "top" }}>
        <button
          type="button"
          className={cx(styles.button, active && styles.active)}
          data-dock-app={entry.id}
          aria-label={running ? t("dock.running", { app: title }) : title}
          onClick={onActivate}
        >
          {entry.picture}
        </button>
      </ContextMenuArea>
      {running && <span className={styles.indicator} aria-hidden="true" data-minimized={minimized || undefined} />}
    </li>
  );
}
