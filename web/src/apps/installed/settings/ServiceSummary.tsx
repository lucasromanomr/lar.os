import type { AppSettingsDto } from "@/api/appJobs";
import { Badge, Button, ListGroup, ListRow, Section } from "@/design";
import { t } from "@/i18n";
import { serviceSettings } from "./serviceSettings";
import styles from "./ServiceSummary.module.css";

type Props = { settings: AppSettingsDto; onEdit?: () => void };

/** Saved per-service values with the underlying Compose value beside any LarOS override. */
export function ServiceSummary({ settings, onEdit }: Props) {
  if (!settings.fileServices?.length) return null;
  return (
    <Section inset={false} title={t("installed.defaults.services")} action={onEdit && (
      <Button size="sm" variant="plain" onClick={onEdit}>{t("installed.settings.runtime")}</Button>
    )}>
      <ListGroup footer={onEdit ? undefined : t("installed.defaults.scope")}>
        {settings.fileServices.map((file) => {
          const details = serviceSettings(settings, file);
          const changed = details.some((d) => d.override !== null);
          return (
            <ListRow
              key={file.service}
              title={
                <span className={styles.name}>
                  {file.service}
                  <Badge tone={changed ? "accent" : "neutral"}>{t(changed ? "installed.defaults.custom" : "installed.defaults.compose")}</Badge>
                </span>
              }
              subtitle={
                <span className={styles.details}>
                  {details.map(({ label, base, override }) => (
                    <span className={styles.setting} key={label}>
                      {label}
                      <strong>{override ?? base}</strong>
                      {override && <span>{t("installed.defaults.original", { value: base })}</span>}
                    </span>
                  ))}
                </span>
              }
            />
          );
        })}
      </ListGroup>
    </Section>
  );
}
