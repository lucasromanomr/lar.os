import { Button, Dialog, ListGroup, ListRow, Toggle } from "@/design";
import { t } from "@/i18n";
import { AppFields } from "./AppFields";
import { ClockFields } from "./ClockFields";
import { LinksFields } from "./LinksFields";
import { NoteFields } from "./NoteFields";
import { WeatherFields } from "./WeatherFields";
import { WidgetLookFields } from "./WidgetLookFields";
import { infoName, widgetName } from "./WidgetView";
import { type HomeWidget, WIDGET_INFO, type WidgetList, type WidgetPatch, patchWidget, removeWidget, resizeWidget, toggleInfo } from "./widgetModel";
import styles from "./HomeEdit.module.css";

type Props = {
  id: string;
  /** The widgets it is one of, and how to change them (the home screen's or the desktop's). */
  widgets: readonly HomeWidget[];
  update: (change: (list: WidgetList) => WidgetList) => void;
  onClose: () => void;
};

/** Size, look, details and the kind's own settings of one widget, or its removal. Changes apply at once. */
export function WidgetSettings({ id, widgets, update, onClose }: Props) {
  const widget = widgets.find((w) => w.id === id);
  if (!widget) return null;
  const name = widgetName(widget.kind);
  const details = WIDGET_INFO[widget.kind];
  const patch = (change: WidgetPatch) => update((layout) => patchWidget(layout, id, change));
  const remove = () => {
    update((layout) => removeWidget(layout, id));
    onClose();
  };
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("home.customize", { name })}
      actions={
        <>
          <Button variant="danger" onClick={remove}>{t("home.removeWidget")}</Button>
          <Button variant="primary" onClick={onClose}>{t("home.done")}</Button>
        </>
      }
    >
      <div className={styles.settings}>
        {widget.kind === "note" && <NoteFields widget={widget} onPatch={patch} />}
        {widget.kind === "app" && <AppFields widget={widget} onPatch={patch} />}
        {widget.kind === "weather" && <WeatherFields widget={widget} onPatch={patch} />}
        <WidgetLookFields widget={widget} onResize={(size) => update((layout) => resizeWidget(layout, id, size))} onPatch={patch} />
        {widget.kind === "clock" && <ClockFields widget={widget} onPatch={patch} />}
        {widget.kind === "links" && <LinksFields widget={widget} onPatch={patch} />}
        {details.length > 0 && (
          <ListGroup title={t("home.show")}>
            {details.map((key) => {
              const on = widget.info.includes(key);
              return (
                <ListRow
                  key={key}
                  title={infoName(key)}
                  trailing={<Toggle checked={on} label={infoName(key)} disabled={on && widget.info.length === 1} onChange={() => update((layout) => toggleInfo(layout, id, key))} />}
                />
              );
            })}
          </ListGroup>
        )}
      </div>
    </Dialog>
  );
}
