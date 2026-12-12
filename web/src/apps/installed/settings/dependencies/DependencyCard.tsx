import { storeApi, type AppDto } from "@/api/apps";
import type { AppDependencyDto } from "@/api/appDependencies";
import { openStoreApp } from "@/apps/store/openStoreApp";
import { Badge, Button, Card, Select, Toggle } from "@/design";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { statusKey, statusTone } from "../../status";
import styles from "./Dependencies.module.css";

type Props = {
  app?: AppDto;
  link: AppDependencyDto;
  disabled: boolean;
  onChange: (next: AppDependencyDto) => void;
  onRemove: () => void;
};

export function DependencyCard({ app, link, disabled, onChange, onRemove }: Props) {
  const name = app?.name ?? link.id;
  const consent = t("installed.dependencies.approve", { name });
  return (
    <Card as="section" className={styles.entry}>
      <div className={styles.row}>
        <h4>{name}</h4>
        {app && <Badge tone={statusTone(app.status)} dot>{t(statusKey(app.status))}</Badge>}
        <Button size="sm" variant="plain" disabled={disabled} onClick={onRemove} aria-label={t("installed.dependencies.removeName", { name })}>
          {t("installed.dependencies.remove")}
        </Button>
      </div>
      <Select
        label={t("installed.dependencies.kind", { name })}
        value={link.required ? "required" : "optional"}
        options={[
          { value: "required", label: t("installed.dependencies.required") },
          { value: "optional", label: t("installed.dependencies.optional") },
        ]}
        disabled={disabled}
        onChange={(kind) => onChange({ ...link, required: kind === "required", approved: false })}
      />
      {app && link.required && (
        <div className={styles.row}>
          <span>{consent}</span>
          <Toggle label={consent} checked={link.approved} disabled={disabled} onChange={(approved) => onChange({ ...link, approved })} />
        </div>
      )}
      {!app && <Missing id={link.id} />}
      {!link.required && <p className={styles.hint}>{t("installed.dependencies.informational")}</p>}
      {link.required && (!app || !link.approved) && <p className={styles.warning}>{t("installed.dependencies.blocked")}</p>}
    </Card>
  );
}

function Missing({ id }: { id: string }) {
  const item = useAsync(id, () => storeApi.app(id));
  return (
    <div className={styles.row}>
      <span>{t("installed.dependencies.missing")}</span>
      {item.data?.runsHere && (
        <Button size="sm" onClick={() => openStoreApp(id)}>{t("installed.dependencies.review", { name: item.data.name })}</Button>
      )}
      {!item.loading && !item.data?.runsHere && <span className={styles.hint}>{t("installed.dependencies.unlisted")}</span>}
    </div>
  );
}
