import { ListGroup, ListRow, Toggle } from "@/design";
import { t } from "@/i18n";
import { toggleReadOnly } from "./draft";
import styles from "./AppSettings.module.css";

type Props = {
  /** Host folders the app mounts. */
  binds: readonly string[];
  readOnly: readonly string[];
  onChange: (readOnly: string[]) => void;
};

/** One switch per folder the app mounts, on when it is mounted read only. */
export function ReadOnlyFolders({ binds, readOnly, onChange }: Props) {
  if (binds.length === 0) return null;
  return (
    <div className={styles.choice}>
      <span className={styles.label}>{t("installed.settings.readOnly")}</span>
      <ListGroup>
        {binds.map((path) => (
          <ListRow
            key={path}
            title={<span className={styles.path}>{path}</span>}
            trailing={
              <Toggle
                label={t("installed.settings.readOnlyFolder", { path })}
                checked={readOnly.includes(path)}
                onChange={(on) => onChange(toggleReadOnly(readOnly, path, on))}
              />
            }
          />
        ))}
      </ListGroup>
    </div>
  );
}
