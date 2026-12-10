import { Boxes, FileText } from "@/design/icons";
import { type PointerEvent, useRef, useState } from "react";
import type { AppDto } from "@/api/apps";
import { AppIcon, ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import { appMenuItems, openAppPage } from "@/lib/appMenu";
import { RemoveDialog } from "@/apps/installed/manage/RemoveDialog";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { PresenceIcon } from "../../common/presence/PresenceIcon";
import { iconFacts } from "../../common/presence/useAppIcons";
import type { Bounds } from "../../wm/geometry";
import { useSettle } from "../settle";
import { startPointerDrag } from "../window/pointerDrag";
import { type Cell, cellToPoint } from "./grid";
import { useDesktopIcons } from "./useDesktopIcons";
import styles from "./DesktopIcons.module.css";

type Props = { bounds: Bounds | null; linkCount: number };

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 4;

/**
 * Installed apps on the desktop. A click opens the app's page; dragging moves the icon to
 * another cell of an invisible grid (the target cell shows only while dragging) and it settles
 * there from where it was let go; right-click or a long press opens its actions.
 */
export function DesktopIcons({ bounds, linkCount }: Props) {
  const { icons, target, drop } = useDesktopIcons(bounds, linkCount);
  const [drag, setDrag] = useState<{ id: string; dx: number; dy: number; cell: Cell | null } | null>(null);
  const { layer, release } = useSettle<HTMLDivElement>();
  const [removing, setRemoving] = useState<AppDto | null>(null);
  const dragged = useRef(false);

  const begin = (id: string) => (event: PointerEvent<HTMLButtonElement>) => {
    dragged.current = false;
    const el = event.currentTarget;
    const start = el.getBoundingClientRect();
    startPointerDrag(
      event,
      ({ dx, dy }) => {
        if (!dragged.current && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        dragged.current = true;
        setDrag({ id, dx, dy, cell: target(id, { x: start.left + dx, y: start.top + dy }) });
      },
      ({ dx, dy, cancelled }) => {
        setDrag(null);
        if (!dragged.current) return;
        release(id, el);
        if (!cancelled) drop(id, { x: start.left + dx, y: start.top + dy });
      },
    );
  };

  return (
    <div ref={layer} className={styles.layer} aria-label={t("desktop.icons")} role="group">
      {drag?.cell && <div className={cx(styles.target, "sq")} style={{ left: cellToPoint(drag.cell).x, top: cellToPoint(drag.cell).y }} aria-hidden="true" />}
      {icons.map((icon) => {
        const { id, appId, app, cell } = icon;
        const facts = iconFacts(icon);
        const { x, y } = cellToPoint(cell);
        const moving = drag?.id === id;
        const offset = moving ? `translate(${drag.dx}px, ${drag.dy}px)` : "";
        const name = facts.name;
        // A ghost (still installing) has no page yet: it opens the live install log.
        const open = () => (app ? openAppPage(app) : openAppSettings(appId, "joblog"));
        const items = app ? appMenuItems(app, { onRemove: setRemoving }) : [{ label: t("appMenu.installLog"), icon: <FileText />, onSelect: open }];
        return (
          <ContextMenuArea key={id} items={items}>
            <button
              type="button"
              data-settle={id}
              className={cx(styles.tile, moving && styles.dragging)}
              style={{ left: x, top: y, transform: offset }}
              onPointerDown={begin(id)}
              onClick={() => !dragged.current && open()}
              title={name}
            >
              <PresenceIcon presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>
                <AppIcon icon={Boxes} tone="indigo" size={52} src={facts.src} />
              </PresenceIcon>
              <span className={styles.label}>{name}</span>
            </button>
          </ContextMenuArea>
        );
      })}
      {removing && <RemoveDialog app={removing} open onOpenChange={(open) => !open && setRemoving(null)} />}
    </div>
  );
}
