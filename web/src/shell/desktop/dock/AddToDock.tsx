import { APPS } from "@/apps/registry";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { useAppIcons } from "../../common/presence/useAppIcons";
import { DOCK_MAX, INSTALLED, putInDock, useKept } from "./dockStore";
import { useDockEntries } from "./useDockEntries";
import styles from "./AddToDock.module.css";

/**
 * Every app that is not in the Dock, system and installed alike: a tap puts it at the end of
 * the Dock. The sheet stays open so several can go in a row; an app leaves the list once added.
 */
export function AddToDock({ onClose }: { onClose: () => void }) {
  const { kept } = useKept();
  const installed = useAppIcons() ?? [];
  const ids = [...APPS.map((app) => app.id), ...installed.map((icon) => `${INSTALLED}${icon.appId}`)].filter((id) => !kept.includes(id));
  const entries = useDockEntries(ids);
  const full = kept.length >= DOCK_MAX;
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("dock.addAppsTitle")}
      description={full ? t("dock.full") : undefined}
      actions={<Button onClick={onClose}>{t("common.close")}</Button>}
    >
      {entries.length === 0 ? (
        <p className={styles.empty}>{t("dock.allIn")}</p>
      ) : (
        <ul className={styles.grid}>
          {entries.map((entry) => (
            <li key={entry.id}>
              <button type="button" className={styles.app} disabled={full} onClick={() => putInDock(entry.id)}>
                {entry.picture}
                <span className={styles.name}>{entry.title}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}
