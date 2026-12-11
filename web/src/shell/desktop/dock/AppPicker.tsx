import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { useDockEntries } from "./useDockEntries";
import styles from "./AddToDock.module.css";

type Props = {
  title: string;
  /** Shown under the title, such as why nothing can be picked now. */
  description?: string;
  /** The apps to offer, as Dock ids (`installed:<appId>` or a system app's id). */
  ids: readonly string[];
  /** Shown when `ids` is empty. */
  empty: string;
  disabled?: boolean;
  onPick: (id: string) => void;
  onClose: () => void;
};

/**
 * A sheet of app tiles to pick from (for the Dock or the desktop). It stays open so several can
 * be picked in a row; the caller drops a picked app from `ids`.
 */
export function AppPicker({ title, description, ids, empty, disabled, onPick, onClose }: Props) {
  const entries = useDockEntries(ids);
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={title} description={description} actions={<Button onClick={onClose}>{t("common.close")}</Button>}>
      {entries.length === 0 ? (
        <p className={styles.empty}>{empty}</p>
      ) : (
        <ul className={styles.grid}>
          {entries.map((entry) => (
            <li key={entry.id}>
              <button type="button" className={styles.app} disabled={disabled} onClick={() => onPick(entry.id)}>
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
