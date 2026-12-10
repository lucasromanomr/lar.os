import { Plus } from "@/design/icons";
import { AppIcon, Button, Dialog, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { MAX_WIDGETS, WIDGET_KINDS, addWidget } from "./homeLayout";
import { updateHome, useHomeLayout } from "./homeStore";
import { WIDGET_LOOK, widgetName } from "./WidgetView";

/** Every widget kind; picking one adds it at the end of the home screen. Kinds can repeat. */
export function AddWidget({ onClose }: { onClose: () => void }) {
  const full = useHomeLayout().widgets.length >= MAX_WIDGETS;
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("home.add.title")}
      description={full ? t("home.add.full", { n: MAX_WIDGETS }) : undefined}
      actions={<Button onClick={onClose}>{t("common.cancel")}</Button>}
    >
      <ListGroup>
        {WIDGET_KINDS.map((kind) => (
          <ListRow
            key={kind}
            leading={<AppIcon icon={WIDGET_LOOK[kind].icon} tone={WIDGET_LOOK[kind].tone} size={32} />}
            title={widgetName(kind)}
            trailing={<Plus aria-hidden="true" />}
            onClick={
              full
                ? undefined
                : () => {
                    updateHome((layout) => addWidget(layout, kind));
                    onClose();
                  }
            }
          />
        ))}
      </ListGroup>
    </Dialog>
  );
}
