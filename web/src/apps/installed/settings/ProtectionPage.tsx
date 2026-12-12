import { useState } from "react";
import { protectionApi } from "@/api/appProtection";
import type { AppProtectionDto } from "@/api/generated/AppProtectionDto";
import { requestOpenApp } from "@/apps/openRequests";
import { openSettingsPage } from "@/apps/settings/navigation";
import { Button, Card, Section, Select, SheetFooter, Spinner } from "@/design";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { failureText, type SaveState } from "./advanced/useSaveSettings";
import { RecoveryPoints } from "./RecoveryPoints";
import { SaveFeedback } from "./SaveFeedback";
import { useReloadAfterJob } from "./useReloadAfterJob";
import styles from "./AppSettings.module.css";

type Props = { appId: string; busy: boolean; refresh: string; onClose: () => void };

/** Only fetch Docker mounts and the latest repository status when this page is opened. */
export function ProtectionPage({ appId, busy, refresh, onClose }: Props) {
  const loaded = useAsync(appId, () => protectionApi.get(appId));
  const [state, setState] = useState<SaveState>("idle");
  useReloadAfterJob(refresh, busy, loaded.reload);

  if (loaded.failed) return (
    <div className={styles.choice}>
      <p className={styles.error} role="alert">{t("common.loadFailed")}</p>
      <Button onClick={loaded.reload}>{t("common.retry")}</Button>
    </div>
  );
  if (!loaded.data) return <Spinner label={t("common.loading")} />;
  const data = loaded.data;
  const sending = state === "sending" || busy || loaded.loading;
  const save = async (planId: number | null) => {
    setState("sending");
    try {
      await protectionApi.save(appId, { required: planId !== null, planId });
      setState("saved");
      loaded.reload();
    } catch (error) {
      setState({ error: failureText(error) });
    }
  };
  const backups = () => {
    onClose();
    openSettingsPage("backups");
    requestOpenApp("settings");
  };
  return (
    <>
      <Policy key={`${data.required}:${data.planId}`} data={data} disabled={sending} save={save} state={state} />
      <Section inset={false} title={t("installed.protection.coverage")}>
        <Card className={styles.choice}>
          {data.included.length > 0
            ? <p className={styles.hint}>{t("installed.protection.includes")}</p>
            : <p role="alert" className={styles.error}>{t("installed.protection.unknown")}</p>}
          {data.included.map((path) => <p key={path} className={styles.path}>{path}</p>)}
          {data.skipped.length > 0 && <strong>{t("installed.protection.skipped")}</strong>}
          {data.skipped.map((path) => <p key={path} className={styles.path}>{path}</p>)}
          <p className={styles.hint}>{t("installed.protection.limits")}</p>
          <Button size="sm" onClick={backups}>{t("installed.protection.plans")}</Button>
        </Card>
      </Section>
      <RecoveryPoints appId={appId} data={data} disabled={sending} onBackups={backups} />
    </>
  );
}

type PolicyProps = { data: AppProtectionDto; disabled: boolean; state: SaveState; save: (plan: number | null) => Promise<void> };

function Policy({ data, disabled, state, save }: PolicyProps) {
  const missing = data.required && !data.plans.some((p) => p.id === data.planId);
  const initial = missing ? "missing" : String(data.planId ?? "off");
  const [choice, setChoice] = useState(initial);
  const changed = initial !== choice;
  return (
    <Section inset={false} title={t("installed.protection.title")}>
      <p className={styles.hint}>{t("installed.protection.hint")}</p>
      <Select
        label={t("installed.protection.destination")} value={choice} onChange={setChoice} disabled={disabled}
        options={[
          { value: "off", label: t("installed.protection.off") },
          ...(missing ? [{ value: "missing", label: t("installed.protection.missing") }] : []),
          ...data.plans.map((p) => ({ value: String(p.id), label: p.name })),
        ]}
      />
      {missing && <p role="alert" className={styles.error}>{t("installed.protection.blocked")}</p>}
      {!data.plans.length && <p className={styles.hint}>{t("installed.protection.noPlans")}</p>}
      <SheetFooter cancel={t("common.close")} start={<SaveFeedback state={state} changed={changed} />}>
        <Button variant="primary" disabled={disabled || !changed || choice === "missing"} onClick={() => void save(choice === "off" ? null : Number(choice))}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}
