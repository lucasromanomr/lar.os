import { Button, Dialog, ListGroup, ListRow, Segmented, Toggle } from "@/design";
import { t } from "@/i18n";
import { WIDGET_INFO, WIDGET_SIZES, removeWidget, resizeWidget, toggleInfo } from "./homeLayout";
import { updateHome, useHomeLayout } from "./homeStore";
import { infoName, widgetName } from "./WidgetView";
import styles from "./HomeEdit.module.css";

/** Size and details of one home screen widget, or its removal. Changes apply at once. */
export function WidgetSettings({ id, onClose }: { id: string; onClose: () => void }) {
  const widget = useHomeLayout().widgets.find((w) => w.id === id);
  if (!widget) return null;
  const name = widgetName(widget.kind);
  const details = WIDGET_INFO[widget.kind];
  const remove = () => {
    updateHome((layout) => removeWidget(layout, id));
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
          onChange={(size) => updateHome((layout) => resizeWidget(layout, id, size))}
        />
        {details.length > 0 && (
          <ListGroup title={t("home.show")}>
            {details.map((key) => {
              const on = widget.info.includes(key);
              return (
                <ListRow
                  key={key}
                  title={infoName(key)}
                  trailing={<Toggle checked={on} label={infoName(key)} disabled={on && widget.info.length === 1} onChange={() => updateHome((layout) => toggleInfo(layout, id, key))} />}
                />
              );
            })}
          </ListGroup>
        )}
      </div>
    </Dialog>
  );
}
