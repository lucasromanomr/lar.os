import { useId } from "react";
import type { ConvertedAppDto } from "@/api/appJobs";
import { PermissionList } from "@/apps/store/install/PermissionList";
import { Badge, TextField } from "@/design";
import { t } from "@/i18n";
import type { CustomForm, CustomFormErrors } from "./customForm";
import styles from "./Manage.module.css";

type Props = {
  converted: ConvertedAppDto;
  form: CustomForm;
  errors: CustomFormErrors;
  onChange: (key: keyof CustomForm, value: string) => void;
};

/** Second step of "Add custom app": what will be installed, with the file still editable. */
export function ReviewStep({ converted, form, errors, onChange }: Props) {
  const composeId = useId();
  const { preview, warnings } = converted;
  const shown = (key: keyof CustomForm) => (errors[key] ? t(errors[key]) : undefined);
  return (
    <div className={styles.form}>
      <TextField label={t("installed.custom.name")} value={form.name} error={shown("name")} onChange={(e) => onChange("name", e.currentTarget.value)} />
      <div className={styles.pair}>
        <TextField label={t("installed.custom.id")} value={form.id} error={shown("id")} spellCheck={false} onChange={(e) => onChange("id", e.currentTarget.value)} />
        <TextField label={t("installed.custom.webPort")} inputMode="numeric" value={form.webPort} error={shown("webPort")} onChange={(e) => onChange("webPort", e.currentTarget.value)} />
      </div>
      {warnings.length > 0 && (
        <ul className={styles.warnings} aria-label={t("installed.custom.warnings")}>
          {warnings.map((w) => (
            <li key={w}>{w}</li>
          ))}
        </ul>
      )}
      <h3 className={styles.heading}>{t("apps.store.perm.title")}</h3>
      <PermissionList permissions={preview.permissions} />
      {preview.ports.length > 0 && (
        <>
          <h3 className={styles.heading}>{t("apps.store.ports.title")}</h3>
          <ul className={styles.portList}>
            {preview.ports.map((p) => (
              <li key={`${p.service}-${p.port}-${p.protocol}`}>
                <span>{t("apps.store.ports.port", { port: p.port, protocol: p.protocol.toUpperCase() })}</span>
                {p.inUse && <Badge tone="warning">{t("installed.custom.portTaken")}</Badge>}
              </li>
            ))}
          </ul>
        </>
      )}
      <label htmlFor={composeId} className={styles.label}>
        {t("installed.custom.compose")}
      </label>
      <textarea
        id={composeId}
        className={styles.compose}
        value={form.compose}
        spellCheck={false}
        aria-invalid={errors.compose ? true : undefined}
        onChange={(e) => onChange("compose", e.currentTarget.value)}
      />
      {errors.compose && <p className={styles.error}>{t(errors.compose)}</p>}
    </div>
  );
}
