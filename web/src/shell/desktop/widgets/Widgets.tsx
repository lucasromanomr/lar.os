import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { Pencil, Plus, Trash2 } from "@/design/icons";
import { type PointerEvent, useState } from "react";
import { ContextMenuArea, type MenuItem, cx } from "@/design";
import { t } from "@/i18n";
import { useMetrics } from "../../common/useMetrics";
import { type HomeWidget, removeWidget } from "../../handheld/home/widgetModel";
import { WidgetSettings } from "../../handheld/home/WidgetSettings";
import { WidgetView, widgetName } from "../../handheld/home/WidgetView";
import type { Bounds, Rect } from "../../wm/geometry";
import { type Point, moveItem } from "../layoutStore";
import { useSettle } from "../settle";
import { startPointerDrag } from "../window/pointerDrag";
import { AddPanel } from "./AddPanel";
import { type WidgetId, type WidgetSpot, dropSpot, placedOf } from "./widgetLayout";
import { updateDesktopWidgets } from "./widgetStore";
import styles from "./Widgets.module.css";

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 4;

type Drag = { id: WidgetId; dx: number; dy: number; target: Point | null };
type Props = {
  bounds: Bounds | null;
  spots: readonly WidgetSpot[];
  iconBounds: readonly Rect[];
  widgets: HomeWidget[];
  summary: SystemSummaryDto | null;
};

/**
 * Glass widgets on the wallpaper, under the windows. Each one is its own block: drag it and
 * it lands on the nearest free cell of an invisible grid (shown only while dragging), saved
 * with the rest of the desktop layout. Right-click or a long press customises (size, details),
 * removes or adds widgets, with the same editors as the home screen.
 */
export function Widgets({ bounds, spots, iconBounds, widgets, summary }: Props) {
  const metrics = useMetrics();
  const { layer, release } = useSettle<HTMLDivElement>();
  const [drag, setDrag] = useState<Drag | null>(null);
  const [customizing, setCustomizing] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const byId = new Map(widgets.map((widget) => [`widget:${widget.id}`, widget]));
  const menu = (id: string, name: string): MenuItem[] => [
    { label: t("home.customize", { name }), icon: <Pencil />, onSelect: () => setCustomizing(id) },
    { label: t("home.addWidget"), icon: <Plus />, onSelect: () => setAdding(true) },
    { kind: "separator" },
    { label: t("home.removeWidget"), icon: <Trash2 />, danger: true, onSelect: () => updateDesktopWidgets((list) => removeWidget(list, id)) },
  ];

  const begin = (id: WidgetId, from: Point) => (event: PointerEvent<HTMLDivElement>) => {
    // Links and buttons inside a widget (shortcuts, player controls) keep their own click.
    if (event.target instanceof Element && event.target.closest("a, button, input")) return;
    let moved = false;
    const el = event.currentTarget;
    const targetAt = (dx: number, dy: number) =>
      bounds ? dropSpot(id, { x: from.x + dx, y: from.y + dy }, spots, bounds.width, bounds.height, iconBounds) : null;
    startPointerDrag(
      event,
      ({ dx, dy }) => {
        if (!moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        moved = true;
        setDrag({ id, dx, dy, target: targetAt(dx, dy) });
      },
      ({ dx, dy, cancelled }) => {
        setDrag(null);
        if (!moved) return;
        release(id, el);
        if (cancelled) return;
        const target = targetAt(dx, dy);
        if (target) moveItem(id, target, widgets.map((widget) => placedOf(widget).id));
      },
    );
  };

  const dragged = drag ? spots.find((s) => s.id === drag.id) : undefined;
  return (
    <div ref={layer} className={styles.layer} role="group" aria-label={t("shell.widgets")}>
      {drag?.target && dragged && (
        <div className={cx(styles.target, "sq")} style={{ left: drag.target.x, top: drag.target.y, width: dragged.size.w, height: dragged.size.h }} aria-hidden="true" />
      )}
      {spots.map(({ id, size, spot }) => {
        const widget = byId.get(id);
        if (!widget) return null;
        const moving = drag?.id === id;
        return (
          <ContextMenuArea key={id} items={menu(widget.id, widgetName(widget.kind))}>
            <div
              data-settle={id}
              className={cx(styles.slot, moving && styles.dragging)}
              style={{ left: spot.x, top: spot.y, width: size.w, height: size.h, translate: moving ? `${drag.dx}px ${drag.dy}px` : undefined }}
              onPointerDown={begin(id, spot)}
            >
              <WidgetView widget={widget} metrics={metrics} summary={summary} />
            </div>
          </ContextMenuArea>
        );
      })}
      {customizing && <WidgetSettings id={customizing} widgets={widgets} update={updateDesktopWidgets} onClose={() => setCustomizing(null)} />}
      {adding && <AddPanel onClose={() => setAdding(false)} />}
    </div>
  );
}
