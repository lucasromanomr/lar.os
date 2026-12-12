import type { AppDto } from "@/api/generated/AppDto";
import { Select, TextArea, Toggle } from "@/design";
import { t } from "@/i18n";
import type { PlanForm } from "./planForm";
import styles from "./Backups.module.css";

type Props = {
  form: PlanForm;
  apps: readonly AppDto[];
  set: (patch: Partial<PlanForm>) => void;
};

/** What a plan copies: the settings, all apps or some, extra folders, and whether apps pause. */
export function PlanContentFields({ form, apps, set }: Props) {
  const toggleApp = (id: string, on: boolean) =>
    set({ apps: on ? [...form.apps, id] : form.apps.filter((a) => a !== id) });
  const row = (label: string, checked: boolean, onChange: (on: boolean) => void) => (
    <label className={styles.switchRow}>
      {label}
      <Toggle label={label} checked={checked} onChange={onChange} />
    </label>
  );
  const profiles = (["system", "appSettings", "full", "custom", ...(form.profile === "legacy" ? ["legacy" as const] : [])] as const)
    .map((value) => ({ value, label: t(`settings.backups.form.profile.${value}`) }));
  return (
    <>
      <Select label={t("settings.backups.form.profile")} options={profiles} value={form.profile} onChange={(profile) => set({ profile })} />
      <p className={styles.note}>{t(`settings.backups.form.profileHint.${form.profile}`)}</p>
      {(form.profile === "custom" || form.profile === "legacy") && <>
      {row(t("settings.backups.form.system"), form.system, (system) => set({ system }))}
      {row(t("settings.backups.form.allApps"), form.allApps, (allApps) => set({ allApps }))}
      {!form.allApps && (
        <div className={styles.appList}>
          {apps.length === 0 && <p className={styles.note}>{t("settings.backups.form.noApps")}</p>}
          {apps.map((app) => (
            <span key={app.id}>{row(app.name, form.apps.includes(app.id), (on) => toggleApp(app.id, on))}</span>
          ))}
        </div>
      )}
      {row(t("settings.backups.form.stopApps"), form.stopApps, (stopApps) => set({ stopApps }))}
      <p className={styles.note}>{t("settings.backups.form.stopAppsHint")}</p>
      <TextArea label={t("settings.backups.form.folders")} value={form.folders} rows={3} placeholder="Documents"
        onChange={(e) => set({ folders: e.currentTarget.value })} />
      <p className={styles.note}>{t("settings.backups.form.foldersHint")}</p>
      </>}
      {form.profile === "full" && <>
        {row(t("settings.backups.form.stopApps"), form.stopApps, (stopApps) => set({ stopApps }))}
        <p className={styles.note}>{t("settings.backups.form.stopAppsHint")}</p>
      </>}
    </>
  );
}
