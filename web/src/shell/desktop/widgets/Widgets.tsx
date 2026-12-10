import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { type PointerEvent, type ReactNode, useRef, useState } from "react";
import { cx } from "@/design";
import { t } from "@/i18n";
import { useMetrics } from "../../common/useMetrics";
import { setPart, useLayout } from "../layoutStore";
import { useWorkspaceBounds } from "../useWorkspaceBounds";
import { startPointerDrag } from "../window/pointerDrag";
import { NetworkWidget } from "./NetworkWidget";
import { StorageWidget } from "./StorageWidget";
import { SystemWidget } from "./SystemWidget";
import { UptimeWidget } from "./UptimeWidget";
import { type WidgetId, widgetSpots } from "./widgetLayout";
import styles from "./Widgets.module.css";

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 4;

/**
 * Glass widgets on the wallpaper, under the windows. Each one is its own block: drag it
 * anywhere and the spot is saved with the rest of the desktop layout.
 */
export function Widgets({ summary }: { summary: SystemSummaryDto | null }) {
  const metrics = useMetrics();
  const layer = useRef<HTMLDivElement>(null);
  const bounds = useWorkspaceBounds(layer);
  const layout = useLayout();
  const [drag, setDrag] = useState<{ id: WidgetId; dx: number; dy: number } | null>(null);

  const content: Record<WidgetId, ReactNode> = {
    "widget:storage": <StorageWidget metrics={metrics} />,
    "widget:system": <SystemWidget metrics={metrics} />,
    "widget:network": <NetworkWidget metrics={metrics} />,
    "widget:uptime": <UptimeWidget summary={summary} />,
  };
  // Wait for the saved layout, or the widgets would first show at their default spots and jump.
  const spots = bounds && layout ? widgetSpots(layout, bounds.width, bounds.height) : [];

  const begin = (id: WidgetId, from: { x: number; y: number }) => (event: PointerEvent<HTMLDivElement>) => {
    let moved = false;
    startPointerDrag(
      event,
      ({ dx, dy }) => {
        if (!moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        moved = true;
        setDrag({ id, dx, dy });
      },
      ({ dx, dy }) => {
        setDrag(null);
        if (!moved || !bounds) return;
        const next = spots.map(({ id: key, spot }) => [key, key === id ? { x: from.x + dx, y: from.y + dy } : spot] as const);
        // Save every widget's spot, fitted again so the dropped one snaps to the grid.
        const fitted = widgetSpots(new Map(next), bounds.width, bounds.height);
        setPart("widget:", fitted.map(({ id: key, spot }) => [key, spot]));
      },
    );
  };

  return (
    <div ref={layer} className={styles.layer} role="group" aria-label={t("shell.widgets")}>
      {spots.map(({ id, size, spot }) => {
        const moving = drag?.id === id;
        return (
          <div
            key={id}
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
