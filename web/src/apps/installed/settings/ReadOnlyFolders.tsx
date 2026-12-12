import type { AppSettingsDto } from "@/api/appJobs";
import { ListGroup, ListRow, Toggle } from "@/design";
import { t } from "@/i18n";
import { toggleReadOnly } from "./draft";
import { bindAccess } from "./serviceSettings";
import styles from "./AppSettings.module.css";

type Props = {
  files: AppSettingsDto["fileServices"];
  /** Host folders the app mounts. */
  binds: readonly string[];
  readOnly: readonly string[];
  onChange: (readOnly: string[]) => void;
};

/** One switch per folder the app mounts, on when it is mounted read only. */
export function ReadOnlyFolders({ files, binds, readOnly, onChange }: Props) {
  if (binds.length === 0) return null;
  return (
    <div className={styles.choice}>
      <span className={styles.label}>{t("installed.settings.readOnly")}</span>
      <ListGroup>
        {binds.map((path, index) => {
          const access = bindAccess(files, index);
          const fixed = access === "readOnly" && !readOnly.includes(path);
          return (
            <ListRow
              key={path}
              title={<span className={styles.path}>{path}</span>}
              subtitle={access === "writable" ? undefined : t(`installed.defaults.${access}`)}
              trailing={
                <Toggle
                  label={t("installed.settings.readOnlyFolder", { path })}
                  checked={fixed || readOnly.includes(path)}
                  disabled={fixed}
                  onChange={(on) => onChange(toggleReadOnly(readOnly, path, on))}
                />
              }
            />
          );
        })}
      </ListGroup>
    </div>
  );
}
