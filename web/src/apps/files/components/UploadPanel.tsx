import { cx } from "@/design";
import { t } from "@/i18n";
import type { Uploads } from "../hooks/useUploads";
import { isFinished } from "../lib/uploads";
import { UploadRow } from "./UploadRow";
import styles from "./UploadPanel.module.css";

/** Floating card in the corner listing uploads with their progress. Hidden when empty. */
export function UploadPanel({ uploads }: { uploads: Uploads }) {
  const { tasks } = uploads;
  if (tasks.length === 0) return null;
  const done = tasks.filter((task) => task.status === "done").length;
  const anyFinished = tasks.some(isFinished);
  return (
    <section className={cx(styles.panel, "material-thick", "sq")} aria-label={t("files.uploads.title")}>
      <header className={styles.header}>
        <div>
          <h3 className={styles.title}>{t("files.uploads.title")}</h3>
          <p className={styles.summary}>{t("files.uploads.summary", { done, total: tasks.length })}</p>
        </div>
        {anyFinished && (
          <button type="button" className={styles.clear} onClick={uploads.clear}>
            {t("files.uploads.clear")}
          </button>
        )}
      </header>
      <ul className={styles.rows}>
        {tasks.map((task) => (
          <UploadRow key={task.id} task={task} onCancel={uploads.cancel} onResolve={uploads.resolve} />
        ))}
      </ul>
    </section>
  );
}
