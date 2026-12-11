import { Boxes } from "@/design/icons";
import { type PointerEvent, useRef, useState } from "react";
import type { AppDto } from "@/api/apps";
import type { Link } from "@/api/links";
import { AppIcon, ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import { RemoveDialog } from "@/apps/installed/manage/RemoveDialog";
import { LinkDialog } from "../../common/links/LinkDialog";
import { LinkPicture } from "../../common/links/LinkPicture";
import { PresenceIcon } from "../../common/presence/PresenceIcon";
import { iconFacts } from "../../common/presence/useAppIcons";
import type { Bounds } from "../../wm/geometry";
import { hoverDock, dropOnDock } from "../dock/dockDrop";
import { useKept } from "../dock/dockStore";
import { useSettle } from "../settle";
import { startPointerDrag } from "../window/pointerDrag";
import { type Cell, cellToScreen } from "./grid";
import { iconMenu, openIcon } from "./iconMenu";
import { type PlacedApp, useDesktopIcons } from "./useDesktopIcons";
import styles from "./DesktopIcons.module.css";

type Props = { bounds: Bounds | null; links: readonly Link[] };

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 4;

/**
 * App icons and link shortcuts on the desktop (installed apps, system apps put there, links). A click opens the app; dragging moves the icon to
 * another cell of an invisible grid (the target cell shows only while dragging) and it settles
 * there from where it was let go, or, dropped on the Dock, stays put and goes into the Dock;
 * right-click or a long press opens its actions.
 */
export function DesktopIcons({ bounds, links }: Props) {
  const { icons, target, drop, scale } = useDesktopIcons(bounds, links);
  const [drag, setDrag] = useState<{ id: string; dx: number; dy: number; cell: Cell | null } | null>(null);
  const { layer, release } = useSettle<HTMLDivElement>();
  const [removing, setRemoving] = useState<AppDto | null>(null);
  const [editing, setEditing] = useState<Link | null>(null);
  const dragged = useRef(false);
  const dock = useKept();

  const begin = (id: string, dockId: string | null) => (event: PointerEvent<HTMLButtonElement>) => {
    dragged.current = false;
    const el = event.currentTarget;
    const start = el.getBoundingClientRect();
    startPointerDrag(
      event,
      ({ dx, dy, clientX, clientY }) => {
        if (!dragged.current && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        dragged.current = true;
        // Over the Dock the icon goes into it rather than to a cell: no cell outline then.
        const overDock = dockId !== null && hoverDock({ x: clientX, y: clientY });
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
        else if (dockId === null || !dropOnDock(dockId, clientX, clientY)) drop(id, { x: start.left + dx, y: start.top + dy });
      },
    );
  };

  return (
    <div ref={layer} className={styles.layer} aria-label={t("desktop.icons")} role="group">
      {drag?.cell && <div className={cx(styles.target, "sq")} style={{ left: cellToScreen(drag.cell, scale).x, top: cellToScreen(drag.cell, scale).y }} aria-hidden="true" />}
      {icons.map((icon) => {
        const moving = drag?.id === icon.id;
        const { x, y } = cellToScreen(icon.cell, scale);
        return (
          <ContextMenuArea key={icon.id} items={iconMenu(icon, dock, setRemoving, setEditing)}>
            <button
              type="button"
              data-settle={icon.id}
              className={cx(styles.tile, moving && styles.dragging)}
              style={{ left: x, top: y, transform: moving ? `translate(${drag.dx}px, ${drag.dy}px)` : "" }}
              onPointerDown={begin(icon.id, icon.link ? null : icon.deskId)}
              onClick={() => !dragged.current && openIcon(icon)}
              title={iconName(icon)}
            >
              <IconPicture icon={icon} />
              <span className={styles.label}>{iconName(icon)}</span>
            </button>
          </ContextMenuArea>
        );
      })}
      {editing && <LinkDialog link={editing} onClose={() => setEditing(null)} />}
      {removing && <RemoveDialog app={removing} open onOpenChange={(open) => !open && setRemoving(null)} />}
    </div>
  );
}

const iconName = (icon: PlacedApp) => (icon.link ? icon.link.title : icon.system ? t(icon.system.titleKey) : iconFacts(icon.entry).name);

/** Icon edge: 52 px times Settings > Appearance > Icon size. */
const EDGE = "calc(52px * var(--icon-scale))";

function IconPicture({ icon }: { icon: PlacedApp }) {
  if (icon.link) return <LinkPicture link={icon.link} size={EDGE} />;
  if (icon.system) return <AppIcon icon={icon.system.icon} tone={icon.system.tone} size={EDGE} />;
  const facts = iconFacts(icon.entry);
  return (
    <PresenceIcon presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>
      <AppIcon icon={Boxes} tone="indigo" size={EDGE} src={facts.src} />
    </PresenceIcon>
  );
}
