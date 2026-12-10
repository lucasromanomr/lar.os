import { Boxes } from "@/design/icons";
import { type PointerEvent, useRef, useState } from "react";
import type { AppDto } from "@/api/apps";
import { AppIcon, ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import { type AppSection, appMenuItems, openAppPage } from "@/lib/appMenu";
import { RemoveDialog } from "@/apps/installed/manage/RemoveDialog";
import type { Bounds } from "../../wm/geometry";
import { startPointerDrag } from "../window/pointerDrag";
import { cellToPoint } from "./grid";
import { useDesktopIcons } from "./useDesktopIcons";
import styles from "./DesktopIcons.module.css";

type Props = {
  bounds: Bounds | null;
  linkCount: number;
  onSettings: (app: AppDto, section: AppSection) => void;
};

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 4;

/**
 * Installed apps on the desktop. A click opens the app's page; dragging moves the icon to
 * another cell; right-click or a long press opens its actions.
 */
export function DesktopIcons({ bounds, linkCount, onSettings }: Props) {
  const { icons, drop } = useDesktopIcons(bounds, linkCount);
  const [drag, setDrag] = useState<{ id: string; dx: number; dy: number } | null>(null);
  const [removing, setRemoving] = useState<AppDto | null>(null);
  const dragged = useRef(false);

  const begin = (id: string) => (event: PointerEvent<HTMLButtonElement>) => {
    dragged.current = false;
    const start = event.currentTarget.getBoundingClientRect();
    startPointerDrag(
      event,
      ({ dx, dy }) => {
        if (!dragged.current && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        dragged.current = true;
        setDrag({ id, dx, dy });
      },
      ({ dx, dy }) => {
        setDrag(null);
        if (dragged.current) drop(id, { x: start.left + dx, y: start.top + dy });
      },
    );
  };

  return (
    <div className={styles.layer} aria-label={t("desktop.icons")} role="group">
      {icons.map(({ id, app, cell }) => {
        const { x, y } = cellToPoint(cell);
        const moving = drag?.id === id;
        const offset = moving ? `translate(${drag.dx}px, ${drag.dy}px)` : "";
        return (
          <ContextMenuArea key={id} items={appMenuItems(app, { onSettings, onRemove: setRemoving })}>
            <button
              type="button"
              className={cx(styles.tile, moving && styles.dragging, app.status === "stopped" && styles.stopped)}
              style={{ left: x, top: y, transform: offset }}
              onPointerDown={begin(id)}
              onClick={() => !dragged.current && openAppPage(app)}
              title={app.name}
            >
              <AppIcon icon={Boxes} tone="indigo" size={52} src={app.icon ?? undefined} />
              <span className={styles.label}>{app.name}</span>
            </button>
          </ContextMenuArea>
        );
      })}
      {removing && <RemoveDialog app={removing} open onOpenChange={(open) => !open && setRemoving(null)} />}
    </div>
  );
}
