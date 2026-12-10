import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { type PointerEvent, type ReactNode, useState } from "react";
import { cx } from "@/design";
import { t } from "@/i18n";
import { useMetrics } from "../../common/useMetrics";
import { type Point, setPart, useLayout } from "../layoutStore";
import { useSettle } from "../settle";
import { useWorkspaceBounds } from "../useWorkspaceBounds";
import { startPointerDrag } from "../window/pointerDrag";
import { NetworkWidget } from "./NetworkWidget";
import { StorageWidget } from "./StorageWidget";
import { SystemWidget } from "./SystemWidget";
import { UptimeWidget } from "./UptimeWidget";
import { type WidgetId, dropSpot, widgetSpots } from "./widgetLayout";
import styles from "./Widgets.module.css";

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 4;

type Drag = { id: WidgetId; dx: number; dy: number; target: Point };

/**
 * Glass widgets on the wallpaper, under the windows. Each one is its own block: drag it and
 * it lands on the nearest free cell of an invisible grid (shown only while dragging), saved
 * with the rest of the desktop layout.
 */
export function Widgets({ summary }: { summary: SystemSummaryDto | null }) {
  const metrics = useMetrics();
  const { layer, release } = useSettle<HTMLDivElement>();
  const bounds = useWorkspaceBounds(layer);
  const layout = useLayout();
  const [drag, setDrag] = useState<Drag | null>(null);

  const content: Record<WidgetId, ReactNode> = {
    "widget:storage": <StorageWidget metrics={metrics} />,
    "widget:system": <SystemWidget metrics={metrics} />,
    "widget:network": <NetworkWidget metrics={metrics} />,
    "widget:uptime": <UptimeWidget summary={summary} />,
  };
  // Wait for the saved layout, or the widgets would first show at their default spots and jump.
  const spots = bounds && layout ? widgetSpots(layout, bounds.width, bounds.height) : [];

  const begin = (id: WidgetId, from: Point) => (event: PointerEvent<HTMLDivElement>) => {
    let moved = false;
    const el = event.currentTarget;
    const targetAt = (dx: number, dy: number) => (bounds ? dropSpot(id, { x: from.x + dx, y: from.y + dy }, spots, bounds.width, bounds.height) : from);
    startPointerDrag(
      event,
      ({ dx, dy }) => {
        if (!moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        moved = true;
        setDrag({ id, dx, dy, target: targetAt(dx, dy) });
      },
      ({ dx, dy, cancelled }) => {
        setDrag(null);
        if (!moved || !bounds) return;
        release(id, el);
        if (cancelled) return;
        const target = targetAt(dx, dy);
        setPart("widget:", spots.map(({ id: key, spot }) => [key, key === id ? target : spot]));
      },
    );
  };

  const dragged = drag ? spots.find((s) => s.id === drag.id) : undefined;
  return (
    <div ref={layer} className={styles.layer} role="group" aria-label={t("shell.widgets")}>
      {drag && dragged && (
        <div className={cx(styles.target, "sq")} style={{ left: drag.target.x, top: drag.target.y, width: dragged.size.w, height: dragged.size.h }} aria-hidden="true" />
      )}
      {spots.map(({ id, size, spot }) => {
        const moving = drag?.id === id;
        return (
          <div
            key={id}
            data-settle={id}
            className={cx(styles.slot, moving && styles.dragging)}
            style={{ left: spot.x, top: spot.y, width: size.w, height: size.h, translate: moving ? `${drag.dx}px ${drag.dy}px` : undefined }}
            onPointerDown={begin(id, spot)}
          >
            {content[id]}
          </div>
        );
      })}
    </div>
  );
}
