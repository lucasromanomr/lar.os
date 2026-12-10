import { Segmented, Select, Toggle } from "@/design";
import { t } from "@/i18n";
import type { ImportOptions } from "../../lib/imports";
import { FAVORITES } from "../../lib/places";
import styles from "./Imports.module.css";

export type ImportFormProps = { options: ImportOptions; onChange: (options: ImportOptions) => void };

/** Destination, copy or move, which files, sorting into date folders and duplicate skipping. */
export function ImportForm({ options, onChange }: ImportFormProps) {
  const set = (patch: Partial<ImportOptions>) => onChange({ ...options, ...patch });
  return (
    <div className={styles.form}>
      <Select
        label={t("files.import.destination")}
        value={options.destination}
        onChange={(destination) => set({ destination })}
        options={FAVORITES.map((place) => ({ value: place.path, label: t(place.label) }))}
      />
      <div className={styles.field}>
        <span className={styles.label}>{t("files.import.what")}</span>
        <Segmented
          label={t("files.import.what")}
          value={options.filter}
          onChange={(filter) => set({ filter })}
          options={[{ value: "media", label: t("files.import.filter.media") }, { value: "all", label: t("files.import.filter.all") }]}
        />
      </div>
      <div className={styles.field}>
        <span className={styles.label}>{t("files.import.how")}</span>
        <Segmented
          label={t("files.import.how")}
          value={options.mode}
          onChange={(mode) => set({ mode })}
          options={[{ value: "copy", label: t("files.import.mode.copy") }, { value: "move", label: t("files.import.mode.move") }]}
        />
        {options.mode === "move" && <p className={styles.note}>{t("files.import.moveHint")}</p>}
      </div>
      <div className={styles.row}>
        <span className={styles.label}>{t("files.import.byDate")}</span>
        <Toggle label={t("files.import.byDate")} checked={options.organize === "by-date"} onChange={(on) => set({ organize: on ? "by-date" : "none" })} />
      </div>
      <div className={styles.row}>
        <span className={styles.label}>{t("files.import.skipDuplicates")}</span>
        <Toggle label={t("files.import.skipDuplicates")} checked={options.skipDuplicates ?? true} onChange={(skipDuplicates) => set({ skipDuplicates })} />
      </div>
    </div>
  );
}
