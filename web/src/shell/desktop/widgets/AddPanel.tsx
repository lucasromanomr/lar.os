import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { WidgetKinds } from "../../handheld/home/AddWidget";
import { MAX_WIDGETS, addWidget } from "../../handheld/home/widgetModel";
import { updateDesktopWidgets, useDesktopWidgets } from "./widgetStore";

/** Adds a widget to the desktop; it lands at the top of the widget column, on the nearest free cell. */
export function AddPanel({ onClose }: { onClose: () => void }) {
  const full = useDesktopWidgets().length >= MAX_WIDGETS;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("home.addWidget")} actions={<Button onClick={onClose}>{t("common.cancel")}</Button>}>
      <WidgetKinds
        full={full}
        onPick={(kind) => {
          updateDesktopWidgets((list) => addWidget(list, kind));
          onClose();
        }}
      />
    </Dialog>
  );
}
