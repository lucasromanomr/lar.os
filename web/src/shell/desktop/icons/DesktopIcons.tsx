import { Boxes, CircleMinus, FileText, PanelBottom } from "@/design/icons";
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
import { hoverDock, dropOnDock } from "../dock/dockDrop";
import { INSTALLED, useKept } from "../dock/dockStore";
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
 * there from where it was let go, or, dropped on the Dock, stays put and goes into the Dock;
 * right-click or a long press opens its actions.
 */
export function DesktopIcons({ bounds, linkCount }: Props) {
  const { icons, target, drop } = useDesktopIcons(bounds, linkCount);
  const [drag, setDrag] = useState<{ id: string; dx: number; dy: number; cell: Cell | null } | null>(null);
  const { layer, release } = useSettle<HTMLDivElement>();
  const [removing, setRemoving] = useState<AppDto | null>(null);
  const dragged = useRef(false);
  const dock = useKept();

  const begin = (id: string, dockId: string) => (event: PointerEvent<HTMLButtonElement>) => {
    dragged.current = false;
    const el = event.currentTarget;
    const start = el.getBoundingClientRect();
    startPointerDrag(
      event,
      ({ dx, dy, clientX, clientY }) => {
        if (!dragged.current && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        dragged.current = true;
        // Over the Dock the icon goes into it rather than to a cell: no cell outline then.
        const overDock = hoverDock({ x: clientX, y: clientY });
        setDrag({ id, dx, dy, cell: overDock ? null : target(id, { x: start.left + dx, y: start.top + dy }) });
      },
      ({ dx, dy, clientX, clientY, cancelled }) => {
        setDrag(null);
        if (!dragged.current) {
          hoverDock(null);
          return;
        }
        release(id, el);
        if (cancelled) hoverDock(null);
        else if (!dropOnDock(dockId, clientX, clientY)) drop(id, { x: start.left + dx, y: start.top + dy });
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
        const dockId = `${INSTALLED}${appId}`;
        const items = [
          ...(app ? appMenuItems(app, { onRemove: setRemoving }) : [{ label: t("appMenu.installLog"), icon: <FileText />, onSelect: open }]),
          { kind: "separator" as const },
          dock.kept.includes(dockId)
            ? { label: t("home.removeFromDock"), icon: <CircleMinus />, onSelect: () => dock.toggle(dockId) }
            : { label: t("dock.keep"), icon: <PanelBottom />, onSelect: () => dock.toggle(dockId) },
        ];
        return (
          <ContextMenuArea key={id} items={items}>
            <button
              type="button"
              data-settle={id}
              className={cx(styles.tile, moving && styles.dragging)}
              style={{ left: x, top: y, transform: offset }}
              onPointerDown={begin(id, dockId)}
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
