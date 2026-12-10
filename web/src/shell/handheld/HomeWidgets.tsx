import { Minus, Pencil, SlidersHorizontal, Trash2 } from "@/design/icons";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import { useMetrics } from "../common/useMetrics";
import { move, removeWidget } from "./home/homeLayout";
import { updateHome, useHomeLayout } from "./home/homeStore";
import { useReorder } from "./home/useReorder";
import { WidgetView, widgetName } from "./home/WidgetView";
import edit from "./home/HomeEdit.module.css";
import styles from "./Handheld.module.css";

type Props = {
  summary: SystemSummaryDto | null;
  editing: boolean;
  onEditHome: () => void;
  onCustomize: (id: string) => void;
};

/**
 * The widgets of this device's home screen, in its saved order and sizes. A long press opens a
 * widget's menu (customise, remove, edit the home screen); while editing they wiggle, drag to
 * reorder, a tap customises and the badge removes.
 */
export function HomeWidgets({ summary, editing, onEditHome, onCustomize }: Props) {
  const metrics = useMetrics();
  const { widgets } = useHomeLayout();
  const { dragging, begin, dragged } = useReorder((from, to) => updateHome((layout) => ({ ...layout, widgets: move(layout.widgets, from, to) })));
  if (widgets.length === 0) return null;
  return (
    <div className={styles.widgets} role="group" aria-label={t("shell.widgets")} data-sorting={dragging !== null || undefined}>
      {widgets.map((widget, index) => {
        const name = widgetName(widget.kind);
        const remove = () => updateHome((layout) => removeWidget(layout, widget.id));
        const cell = cx(edit.cell, widget.size === "wide" && styles.wideWidget, editing && edit.wiggle, dragging === index && edit.lifted);
        const view = <WidgetView widget={widget} metrics={metrics} summary={summary} />;
        if (editing) {
          return (
            <div key={widget.id} className={cell} onPointerDown={begin(index)}>
              {view}
              <button type="button" className={edit.overlay} aria-label={t("home.customize", { name })} onClick={() => !dragged() && onCustomize(widget.id)} />
              <button type="button" className={edit.remove} aria-label={t("home.removeNamed", { name })} onPointerDown={(e) => e.stopPropagation()} onClick={remove}>
                <Minus aria-hidden="true" />
              </button>
            </div>
          );
        }
        return (
          <ContextMenuArea
            key={widget.id}
            items={[
              { label: t("home.customizeWidget"), icon: <SlidersHorizontal />, onSelect: () => onCustomize(widget.id) },
              { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
              { kind: "separator" },
              { label: t("home.removeWidget"), icon: <Trash2 />, danger: true, onSelect: remove },
            ]}
          >
            <div className={cell}>{view}</div>
          </ContextMenuArea>
        );
      })}
    </div>
  );
}
