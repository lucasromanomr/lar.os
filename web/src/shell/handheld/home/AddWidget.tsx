import { Boxes, Plus } from "@/design/icons";
import { visibleApps } from "@/apps/registry";
import { AppIcon, Button, Dialog, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { installedId, showApp } from "./homeApps";
import { MAX_WIDGETS, WIDGET_KINDS, type WidgetKind, addWidget } from "./widgetModel";
import { updateHome, useHomeLayout } from "./homeStore";
import { WIDGET_LOOK, widgetName } from "./WidgetView";
import { PresenceIcon } from "@/lib/appJobs/PresenceIcon";
import { iconFacts, useAppIcons } from "../../common/presence/useAppIcons";
import styles from "./HomeEdit.module.css";

/** Every widget kind to add (kinds can repeat); a full screen says so instead. */
export function WidgetKinds({ full, onPick }: { full: boolean; onPick: (kind: WidgetKind) => void }) {
  return (
    <ListGroup title={t("home.add.widgets")} footer={full ? t("home.add.full", { n: MAX_WIDGETS }) : undefined}>
      {WIDGET_KINDS.map((kind) => (
        <ListRow
          key={kind}
          leading={<AppIcon icon={WIDGET_LOOK[kind].icon} tone={WIDGET_LOOK[kind].tone} size={32} />}
          title={widgetName(kind)}
          trailing={<Plus aria-hidden="true" />}
          onClick={full ? undefined : () => onPick(kind)}
        />
      ))}
    </ListGroup>
  );
}

/**
 * Add to the home screen: every widget kind (kinds can repeat) and the apps removed from it.
 * Picking one adds it at the end and closes.
 */
export function AddWidget({ onClose }: { onClose: () => void }) {
  const layout = useHomeLayout();
  const full = layout.widgets.length >= MAX_WIDGETS;
  const removed = visibleApps().filter((app) => layout.hidden.includes(app.id));
  const removedInstalled = (useAppIcons() ?? []).filter((entry) => layout.hidden.includes(installedId(entry.appId)));
  const pick = (change: Parameters<typeof updateHome>[0]) => () => {
    updateHome(change);
    onClose();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("home.add.title")} actions={<Button onClick={onClose}>{t("common.cancel")}</Button>}>
      <div className={styles.settings}>
        <WidgetKinds full={full} onPick={(kind) => pick((l) => addWidget(l, kind))()} />
        {removed.length + removedInstalled.length > 0 && (
          <ListGroup title={t("home.add.apps")}>
            {removed.map((app) => (
              <ListRow
                key={app.id}
                leading={<AppIcon icon={app.icon} tone={app.tone} size={32} />}
                title={t(app.titleKey)}
                trailing={<Plus aria-hidden="true" />}
                onClick={pick((l) => showApp(l, app.id))}
              />
            ))}
            {removedInstalled.map((entry) => {
              const facts = iconFacts(entry);
              return (
                <ListRow
                  key={entry.appId}
                  leading={
                    <PresenceIcon compact presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>
                      <AppIcon icon={Boxes} tone="indigo" size={32} src={facts.src} />
                    </PresenceIcon>
                  }
                  title={facts.name}
                  trailing={<Plus aria-hidden="true" />}
                  onClick={pick((l) => showApp(l, installedId(entry.appId)))}
                />
              );
            })}
          </ListGroup>
        )}
      </div>
    </Dialog>
  );
}
