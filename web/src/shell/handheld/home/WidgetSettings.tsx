import { Button, Dialog, ListGroup, ListRow, Segmented, Toggle } from "@/design";
import { t } from "@/i18n";
import { type HomeWidget, WIDGET_INFO, WIDGET_SIZES, type WidgetList, removeWidget, resizeWidget, toggleInfo } from "./homeLayout";
import { infoName, widgetName } from "./WidgetView";
import styles from "./HomeEdit.module.css";

type Props = {
  id: string;
  /** The widgets it is one of, and how to change them (the home screen's or the desktop's). */
  widgets: readonly HomeWidget[];
  update: (change: (list: WidgetList) => WidgetList) => void;
  onClose: () => void;
};

/** Size and details of one widget, or its removal. Changes apply at once. */
export function WidgetSettings({ id, widgets, update, onClose }: Props) {
  const widget = widgets.find((w) => w.id === id);
  if (!widget) return null;
  const name = widgetName(widget.kind);
  const details = WIDGET_INFO[widget.kind];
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
        <Segmented
          label={t("home.size")}
          options={WIDGET_SIZES.map((size) => ({ value: size, label: t(`home.size.${size}`) }))}
          value={widget.size}
          onChange={(size) => update((layout) => resizeWidget(layout, id, size))}
        />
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
