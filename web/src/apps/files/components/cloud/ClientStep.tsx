import { TextField } from "@/design";
import { t } from "@/i18n";
import { driveFormProblem, type DriveForm } from "../../lib/cloudDrive";
import { SetupHelp } from "./SetupHelp";
import styles from "./Cloud.module.css";

export type ClientStepProps = { form: DriveForm; onChange: (form: DriveForm) => void };

/** First step: the folder name and the person's own OAuth client id and secret. */
export function ClientStep({ form, onChange }: ClientStepProps) {
  const set = (patch: Partial<DriveForm>) => onChange({ ...form, ...patch });
  const problem = driveFormProblem(form);
  const touched = (value: string) => value.trim() !== "";
  return (
    <div className={styles.form}>
      <TextField label={t("files.cloud.name")} value={form.name} onChange={(e) => set({ name: e.currentTarget.value })}
        error={problem === "name" ? t("files.cloud.nameInvalid") : undefined} />
      <p className={styles.note}>{t("files.cloud.clientHint")}</p>
      <TextField label={t("files.cloud.clientId")} value={form.clientId} autoComplete="off" spellCheck={false}
        placeholder="1234-abc.apps.googleusercontent.com" onChange={(e) => set({ clientId: e.currentTarget.value })}
        error={problem === "clientId" && touched(form.clientId) ? t("files.cloud.clientInvalid") : undefined} />
      <TextField label={t("files.cloud.clientSecret")} type="password" value={form.clientSecret} autoComplete="off"
        onChange={(e) => set({ clientSecret: e.currentTarget.value })}
        error={problem === "clientSecret" && touched(form.clientSecret) ? t("files.cloud.clientInvalid") : undefined} />
      <SetupHelp />
    </div>
  );
}
