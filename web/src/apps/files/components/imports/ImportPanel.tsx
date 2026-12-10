import { cx } from "@/design";
import { t } from "@/i18n";
import type { Imports } from "../../hooks/useImports";
import { isOpen } from "../../lib/imports";
import { ImportRow } from "./ImportRow";
import panel from "../UploadPanel.module.css";

/** Corner card with the imports started or still running. Hidden when empty. */
export function ImportPanel({ imports }: { imports: Imports }) {
  const { jobs } = imports;
  if (jobs.length === 0) return null;
  const running = jobs.filter(isOpen).length;
  return (
    <section className={cx(panel.panel, "material-thick", "sq")} aria-label={t("files.import.panel")}>
      <header className={panel.header}>
        <div>
          <h3 className={panel.title}>{t("files.import.panel")}</h3>
          <p className={panel.summary}>{running > 0 ? t("files.import.running", { n: running }) : t("files.import.allDone")}</p>
        </div>
        {running < jobs.length && (
          <button type="button" className={panel.clear} onClick={imports.clear}>{t("files.uploads.clear")}</button>
        )}
      </header>
      <ul className={panel.rows}>
        {jobs.map((job) => <ImportRow key={job.id} job={job} onCancel={imports.cancel} />)}
      </ul>
    </section>
  );
}
