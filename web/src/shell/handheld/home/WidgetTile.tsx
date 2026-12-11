import { Minus, Pencil, SlidersHorizontal, Trash2 } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { type HomeWidget, removeWidget } from "./widgetModel";
import { updateHome } from "./homeStore";
import { WidgetView, widgetName } from "./WidgetView";
import edit from "./HomeEdit.module.css";

type Props = {
  widget: HomeWidget;
  metrics: SystemMetrics | null;
  summary: SystemSummaryDto | null;
  editing: boolean;
  /** True right after a drag, so the click that ends it does not open the settings. */
  dragged: () => boolean;
  onEditHome: () => void;
  onCustomize: (id: string) => void;
};

/**
 * One home screen widget. A long press opens its menu (customise, edit the home screen,
 * remove); while editing, a tap customises it and the round badge removes it.
 */
export function WidgetTile({ widget, metrics, summary, editing, dragged, onEditHome, onCustomize }: Props) {
  const name = widgetName(widget.kind);
  const remove = () => updateHome((layout) => removeWidget(layout, widget.id));
  const view = <WidgetView widget={widget} metrics={metrics} summary={summary} />;
  if (editing) {
    return (
      <div className={edit.cell}>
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
      items={[
        { label: t("home.customizeWidget"), icon: <SlidersHorizontal />, onSelect: () => onCustomize(widget.id) },
        { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
        { kind: "separator" },
        { label: t("home.removeWidget"), icon: <Trash2 />, danger: true, onSelect: remove },
      ]}
    >
      <div className={edit.cell}>{view}</div>
    </ContextMenuArea>
  );
}
